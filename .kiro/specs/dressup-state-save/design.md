# Design Document: dressup-state-save

## Overview

**Purpose**: 利用者が着せ替えのメニューで選んだ姿を、シェルごとに名前で覚え、次の起動・ゴーストの切り替え・シェルの切り替えと読み直しで戻す。あわせて、着せ替えを最初の姿へまとめて戻す操作を足す。

**Users**: 着せ替えを自分で選ぶ利用者。姿が既定と違う理由をログで追うゴーストとシェルの作者。

**Impact**: シェルの記憶のファイルに、初めて値が書かれる。シェルの切り替えと読み直しの後の姿は、「新しいシェルの既定」から「既定に記録を重ねた姿」に変わる。記録の無いシェルの動きは変わらない。

この文書の `seriko/`・`runtime/`・`session/`・`sylphya/` は、それぞれ `crates/areka-seriko/src/`・`crates/areka-runtime/src/`・`crates/areka-session/src/`・`crates/areka-sylphya/src/` を指す。行数は 2026-12-23 の作業木の値である。

**確かめていないこと**: この文書を書いた環境は Linux で、Windows でのビルド・テスト・SSP の測り・実機の確かめを行っていない。今のコードの動きはソースを読んで確かめた。M1〜M11 はどれも未確認である。上流の `dressup-change-events` と `composite-shell` は設計だけが `main` に在り、`popup-menu-shell-look` は brief だけが在る。どれも実装されていないので、名前と形は設計の文書のとおりと仮定した。

### Goals

- 利用者の操作の結果を、選んだ時に、当てたシェルの記録へ書く。
- 最初に出る姿と起動の一覧が、戻した後の状態になる。
- シェルの定義が変わっても、合う分だけを戻す。
- 覚える変化を決める所を 1 つの関数にし、M1〜M3 の測りが外れたときに直す所を限る。

### Non-Goals

- 着せ替えのメニューのほかの項目と並び（`popup-menu-shell-look`）、2 つのイベントと `addid`（`dressup-change-events`）、合成シェルの借り方（`composite-shell`）。
- 着せ替えの当て方と、ゴーストの読み直しの持ち越し方を変えること。
- SSP が保存した値を読むこと。表情（サーフェスの番号）を残すこと。

## Boundary Commitments

### This Spec Owns

- 着せ替えの記録の型・値の形・鍵 `PersistKey::Dressup`。
- 記録を戻す計算と、戻す時（起動・シェルの差し替え・バルーンの差し替えで忘れたスコープ）。
- 今のシェルの記録（seriko が持つ）と、覚える変化を決める関数 `remembers`。
- 記録を運ぶ線（seriko → UI）と、置き場を名指しする書き `SylphyaMsg::PersistWriteAt`。
- エイリアスのシェルの、書けない置き場の例外。
- 「最初の姿に戻す」の合図とメニューの項目 1 つ。

### Out of Boundary

- 着せ替えのメニューの枠・並び・区切り線の形。無ければ「`popup-menu-shell-look` に仮定すること」の表に従う。
- 知らせの組を送る時機と中身。この spec は上流の控え（`ToldDress`）を呼ぶだけである。
- `static_binds`（`DefaultBinds`）の中身。生の既定のまま使い、記録を混ぜない。
- シェルの切り替えの段取りと、記憶を書けないときの告知の文面。足すのは「着せ替え」の 1 語だけである。

### Allowed Dependencies

- 外部のクレートを足さない。今は `test-support` でだけ付く 2 つの依存を、いつも付く依存にする。記録の型を名指す `areka-session` → `areka-seriko` と、置き場に書けるかを確かめる `areka-runtime` → `areka-user-data` である。どちらも `test-support` の並びから `dep:` の語を外し、重なる `[dev-dependencies]` の行を消す。ほかの `Cargo.toml` は変えない。`areka-seriko` は `areka-sylphya` を知らない。記録の型は `areka-seriko` が持ち、`areka-session` が記憶の鍵と値へ写す。
- `areka-runtime` は `areka-session` を名指さず、呼び返しもしない。起動では、`areka-session` が `areka-runtime` の 2 つの関数の間で記録を読み、値で渡す。差し替えでは、`areka-session` が置き場を値で依頼に載せ、`areka-runtime` の背景のスレッドが、自分のクレートの関数で読む。`areka-session` から `areka-runtime` へは、関数を渡さない。`areka-runtime` から `areka-seriko` へは、書いた結果を送る `DressReporter` を渡す。`prepare_runtime` が作り、中身は `WakingSender` で送るだけである。
- seriko のスレッドは、UI と kanade の返事を待たない。記録は送るだけで、ファイルにも触らない。

### Revalidation Triggers

- `dressup-change-events` の `DressCause`・`send_user_dress`・`change_by_user`・控えの呼び方が変わる変更。`bind-noevent` の合図を送る所が増える変更（今は `Silent` に作者の命令と読み直しの持ち越しが混ざる）。
- `composite-shell` の `ScopeDress`・`DressNote`・`apply_named_bind` の分かれ方が変わる変更。
- `ScopeStates::rebase_shell`・`retain_scopes`・`dynamic_binds` を書く所の変更（`actor-enter` を含む）。
- `shell_carry` が控えるスコープの条件の変更。起こす時に外すスコープがずれる。
- `SessionRemains::finish` の順か、番人（`sylphya/guardian.rs`）の列の決まりの変更。
- シェルの記憶の置き場（`shell_memory_root`）と、使っているシェルを入れ直す道の変更。
- 着せ替えのメニューの操作が `change_by_user` を通らなくなる変更。

## Architecture

### 今の作りで守ること

- 着せ替えの合図と差し替えの依頼は、seriko の 1 本の受信箱を送った順に通る。順はこれだけで決まる。
- `spawn_seriko` は、呼んだスレッドの上で `ScopeStates` を作ってからスレッドを起こす。kanade と番人はその後に起きる（`session/ghost_session.rs` の `boot_wired` が、`runtime/lib.rs` の `prepare_runtime` → `boot_runtime` の順に呼ぶ）。
- 読み直しの控えに着せ替えが載るのは、普通のシェルでは、姿を 1 度でも出し、`dynamic_binds` に組を持つスコープだけである。読み直しの前か後が合成シェルのときは、差か名前の控えの在る全部のスコープが載る（`shell_carry::capture_for_reload`）。差は生の既定との間で取る（`decide_binds`）。
- 番人は、書きを受けた時の置き場を写して列に入れる（`FileWrite::root`）。1 件ごとに層を付けて外すので、今の層と違う置き場へも書ける。
- 記憶のシェルの層は、差し替えの後始末（`finish_shell` の `set_shell_dir`）で初めて付け替わる。
- 降ろすときは、番人が先に止まり、seriko が後に止まる（`SessionRemains::finish`）。

### 選んだ形

```mermaid
graph LR
    Menu[dress menu] -->|user dress and initial| Seriko[seriko live record]
    Script[talk cues] --> Seriko
    Session[session dress memory] -->|DressPlace| Read[runtime read_memory]
    File[(shell memory)] -->|boot read on UI thread| Read
    File -->|switch read on build thread| Read
    Read -->|DressMemory at spawn or in Replace| Seriko
    Seriko -->|DressWrite with root| UI[session drain on UI thread]
    UI -->|PersistWriteAt| Guardian[sylphya guardian]
    Guardian --> File
```

| 決めること | 決定 | 理由 |
|---|---|---|
| 戻し方 | seriko の初期の状態へ入れる。起動は `spawn_seriko` の前半、差し替えは `SerikoReplace::Shell` の腕 | 後から合図を送ると、差し替えの `Rebased` が既定の姿を 1 度出す |
| 戻す計算 | 使えない記録を外してから、着た順に `apply_named_bind` で当てる | 排他・`mustselect` の決まりを 2 か所に書かない。合成シェルでも同じ関数が借り口へ分かれる |
| 今の記録の持ち主 | seriko（`ScopeStates` の子） | 操作と差し替えの順が受信箱で決まる。UI が持つと、受信箱に残る操作の分だけずれる |
| 差し替えで使う記録 | 置き場が今と同じなら seriko の記録、違えば読んだ記録 | 台詞の切れ目を待つ間に選んだ分を失わない |
| 書く人 | seriko が結果を知らせ、UI が置き場を名指しして番人へ頼む | 反対に替える操作・断り・排他の結果は seriko だけが知る。番人は SHIORI の読み直しで入れ替わるので、UI が毎回引く |
| 知らせの中身 | 変わった項目でなく、そのスコープの記録の全体 | 溜まった知らせは最後の 1 件だけを書けばよい。1 回で 1 スコープ 1 件の書きになる |
| 読めなかったファイルの読み直し | 書く側（ふだんは UI のスレッド）が書く直前に行う | seriko を待たせない。起きるのは、読めなかったシェルで着せ替えた時だけである |

採らなかった案は `research.md` の 3 章に在る。

### 記録の状態

`DressMemory`（読んだ結果）は置き場 1 つの分で、seriko はスコープごとに次の状態を持つ。

| 状態 | 入り方 | 戻す時 | 利用者が着せ替えた時 | 「最初の姿に戻す」 |
|---|---|---|---|---|
| 記録なし | ファイルか鍵が無い | 既定のまま。警告なし | 新しい記録を `Put` | 姿だけを戻す。書かない |
| 記録あり | 読めた | 重ねる | 重ねて `Put` | `Remove` |
| 壊れている | 値を読み取れない | 既定。`error!` | 空から始めて `Put`（置き換える） | `Remove` |
| 分からない | ファイルを読めない（全スコープ） | 既定。`warn!` | この走りの操作だけを積んで `Merge` | `Remove`。以後は「記録なし」 |

記録の無い走り（窓の無い起動・テスト・`--offline-dump`）では `DressMemory` を渡さない。seriko は何も覚えず、何も知らせない。

### Technology Stack

今ある Rust のクレートと `tracing` だけを使う。依存・版・ファイルの形式の変更はない。記憶は今の `sylphya.sqlite`、値は文字列である。

## System Flows

### 利用者の操作

メニュー → seriko（当てて、前後を比べ、記録に入れる）→ `DressWrite`（置き場・スコープ・記録の全体）→ UI の汲み出し → `PersistWriteAt` → 番人 → ファイル、の順に進む。

- seriko は送るだけで待たない。線は `wintf` の `waking_channel` で作るので、隠れたキャラクターの操作でも次のフレームで汲まれる。
- 汲み出しは、1 フレームに溜まった分から、置き場とスコープの組ごとに最後の 1 件を選んで書く。

### 起動

`areka-session` の `boot_wired`（UI のスレッド）が、次の 1〜3 を続けて呼ぶ。

1. `areka_runtime::load_runtime_assets` が資産を作って返す。シェルのフォルダと定義はここで決まる。
2. 自分の `dress_memory::boot_dress` を呼ぶ。置き場を決め、`areka_runtime::dress_read::read_memory` で記憶を読み、エイリアスのシェルなら書けるかを確かめ、`DressMemory` を返す。
3. `areka_runtime::prepare_runtime` に、資産と `DressMemory` を値で渡す。その中の `spawn_seriko_with_memory` が、スレッドを起こす前に全部のスコープへ戻す。`carried` のスコープには戻さない。
4. `boot_runtime` で番人と kanade が起きる。上流の起動の一覧は、戻した後の値になる。最初の台本はその後に流れる。

資産を作れなければ `boot_wired` は 1 で戻り、2 へ進まないので、記録は読まれず、変わらない（要件 4.9）。

### ゴーストの読み直しと持ち越し

控えは降ろす前に取れている。`ghost_switch_between.rs` の `boot_target` が、控えのうち着せ替えを持つスコープの番号を資源 `CarriedDress` に置いてから `boot_into` を呼び、戻ったら成否によらず消す。`CarriedDress` は、次の 3 つの番号の並びと、前のシェルが合成シェルだったかを持つ。`boot_dress` は資産ができた後に呼ばれるので、そこで後のシェルが合成かを引数で受け取り、`carried` に入れるスコープを選ぶ。

| 並び | 中身 | `carried` に入れる物 |
|---|---|---|
| 着た組の控え（`ShellCarry::binds`） | 窓が在り、姿を出し、着た組を持つスコープ | 前も後も合成でないとき、起動で窓を作るスコープ（`descript.scopes`）にも在る物 |
| 名前の控え（`ShellCarry::dress`） | 既定との差か名前の控えの在るスコープ | 前か後が合成のとき（`restores_by_lender`）、全部。窓の有無を問わない |
| 初期状態のスコープ | 初登場の役者が立って既定になり、その後に着せ替えの無いスコープ | いつも全部 |

- 合成でないときに窓を作らないスコープを外さないのは、装着の繰り返しが窓の在るスコープしか回らず、控えが使われないからである。外すと、控えも記録も効かない。合成のときは、窓の無いスコープにも控えが戻るので、外さないと記録と二重に重なる。
- 初期状態のスコープは、着た組も名前の控えも持たないので、どちらの控えにも載らない。seriko では、`ScopeStates::dress` に中身の空の `ScopeDress` が在ることで見分けられる（登場の `replace_dress` が入れる）。`WornBinds` の写しにこの番号の集まりを足し、控えを取る時に読む。`restore_scope` と `InitialArm` は、既定に戻した後に空の `ScopeDress` を残さず、項目ごと消す。残すと、この集まりに数えられる。起動で記録を重ねないと指定されたスコープにも、同じ印（中身の空の `ScopeDress`）を残す。残さないと、続けて 2 度目に読み直した時に控えから漏れ、台本が脱がせた物が記録から戻る（要件 3.4）。
- `carried` のスコープも、記録そのものは seriko が持つ。読み直した後の操作は、その記録に重なる。

| 読み直す前の姿 | 控え | 読み直した後 |
|---|---|---|
| 記録から戻したまま（姿を出した） | `dynamic_binds` が在るので載る。生の既定との差＝記録の分 | 生の既定から始まり、差を当てて同じ姿になる。持ち越しは番号で比べるので、作者が番号を振り直した読み直しでは違う姿になりうる。起動し直せば記録の姿に戻る |
| 記録から戻したまま（姿を出していない） | 載らない | 記録から戻る。同じ姿になる |
| 記録の帽子を台本が脱がせた | 載る。差は無い | 記録を重ねないので、脱いだまま |
| 記録も操作も無い | 載らない | 既定 |
| 初登場の役者が立って既定の姿 | 初期状態のスコープとして載る | 記録を重ねないので、既定のまま。起動し直せば記録の姿に戻る |

戻した結果が既定と同じ組になったスコープは、`dynamic_binds` に組を残さない。残すと「持ち越した」と数えられ、読み直しで変わった既定に記録が重ならなくなる。

### シェルの切り替えと読み直し

| 段 | スレッド | 記録に関わること |
|---|---|---|
| 受理（`accept_skin_with`） | UI | 置き場とエイリアスかどうかを決め、値 `DressPlace` で依頼に載せる。ファイルは読まない |
| 資産づくり（`build_shell`） | 背景 | 資産ができた後に、依頼の置き場を `read_memory` に渡し、記録を読み、書けるかを確かめる |
| 待ち | UI | 操作は前のシェルに当たり、前のシェルの置き場の札で書かれる |
| `commit` | UI | `split` が `DressMemory` を `SerikoReplace::Shell` へ移すだけ。ファイルは読まない |
| 差し替え | seriko | 下の順 |

差し替えの腕の順は、（上流の `take_told`）→ `forget_unkept` → `rebase_shell` → **記録を選んで戻す** → 面の戻り先 → アニメの表の入れ替え → `Rebased` とする。`Rebased` が最初から戻した姿を運ぶ。記録に在って窓の無いスコープにも戻す。

- **置き場が同じ**: seriko の記録を使い、読んだ物は捨てる。書けるかの判定も前のままにする。seriko の側が「分からない」で、今度は読めていれば、まだ「分からない」スコープだけ、`merge_later` で読んだ記録にこの走りの操作を重ねて「記録あり」にする。書く側の `Merge` と同じ関数なので、seriko の記録とファイルが食い違わない。
- **置き場が違う**: 読んだ物に入れ替える。
- `commit` より前の失敗・中止・取りやめでは、seriko にも記憶にも何も起きない。
- `commit` の後に窓の置き換えが失敗したとき（`stage = "attach"`）は、seriko は新しいシェル、記憶の層は前のシェルのままになる。操作の知らせは seriko の置き場の札を持つので、正しい記録に入る。どの記録も書き換えない（要件 3.10 のただし書き）。着せ替えが新しいシェルの物になるのは今の動きで、`dressup-change-events` と `shell-descript-default-surface`（どちらも設計が `main` に在る）も同じに扱う。対応表のこの失敗の行（383 行目）は、`shell-descript-default-surface` が持ち主である。同 spec は、頼んだ後の失敗では別名・着せ替え・既定の面が新しいシェルの物になると書く。この spec は、その行に「戻した着せ替えの記録も新しいシェルの物を使い、操作はそのシェルの記録に入る」の 1 文を足すだけにする。

**バルーンの差し替え**でも `forget_unkept` が、窓の無いスコープの着せ替えを捨てる。戻してあった組も消えるので、残すスコープ（`keep`）に無くて記録に在るスコープへ、もう 1 度記録を戻す（要件 3.12）。足した後に外したスコープも、起動の直後と同じ姿に戻る。

SHIORI だけの読み直しでは seriko が残るので、何もしない（要件 3.5）。

### 使っているシェルを入れ直したとき

ゴーストの中のシェルを `refresh,1` の書庫で入れ直すと、記憶のファイルも消える。使っている席の seriko は前の記録を持ったままなので、そのままだと `\![reload,shell]` で前の姿が戻り、次の操作で前の記録がファイルに戻る。入れた後の記録（`install/desk.rs` の `record_installed`）から `reread_installed` を呼び、そのシェルを使っている席の記録を読み直して seriko へ渡す。姿はその場では変えない。`refresh` の無い入れ直しではファイルが残るので、同じ記録が読まれるだけである。ゴーストの書庫は、降ろして入れて起こし直すので、起動の読みで足りる。

**残る危うさ**: フォルダが消えてから `record_installed` が届くまでの短い間に着せ替えると、前の記録の全体が新しいファイルに書かれ、読み直しでもそれが戻る。見え方は、入れ直したのに前の着せ替えが残ることだけで、「最初の姿に戻す」で消せる。起きる間が短いので受け入れる。

### 降ろす時

知らせの線の受け手は `GhostSession` の `SeatedSession` が持ち、`detach_for_reap` で `SessionRemains` へ移る。`finish` が seriko を join した後に、残った知らせを `save_scope` で直に書く。

- seriko が止まった後なので、降ろし始める直前の操作まで全部入る。番人も止まっているので、先に頼んだ書きを追い越さない。
- 降ろす道（ゴーストの切り替え・席だけの終了・アプリの終了）は、どれも `finish` を通る。seriko を join したときは、線が閉じるまで汲む。実行系の終了か join に失敗したときは、`finish` が seriko を待たずに戻る。そのときは、届いている分だけを待たずに汲んで書く（`try_iter`）。最後の操作が落ちうるのは、この失敗の道だけである。
- 書けなければ、今の受け口（`WriteFailureTx`）へ送る。アプリの終了では、後始末の告知（`tell_at_close`）が拾う。
- ゴーストの読み直しは降ろし終えてから起こすので、起動の読みは最後の操作まで含む。

**OS の終了**では、残った知らせ（ふだんは最後の 1 フレームの操作 1 件）の書きが、1 件につき錠を最大 1 秒待つ。この待ちは、終了の期限（合計 3 秒）に数えない。起きるのは、終了の直前に着せ替え、しかも同じ記憶をほかの areka が書いている時だけである。見え方は、終了が 1 件につき最大 1 秒延びるか、OS に打ち切られて最後の 1 回の着せ替えが次の起動で戻らないかのどちらかになる。別の期限の仕組みは作らない。

**SHIORI だけの読み直し**では、組み直しが 1 フレームの中で終わる。その間に来た知らせは線に残り、次のフレームで新しい番人へ渡る。送り手が引けないフレーム（起こし直しに失敗した後など）では、線に残して待つ。

**席を入れ替えたとき**は、線も seriko もセッションと一緒に動くので、取り違えない。

## File Structure Plan

### 新しいファイル

```
crates/areka-seriko/src/          # それぞれに兄弟の *_tests.rs を置く
├── dress_record.rs               # 記録の型・値の形・重ね（純粋）
├── dress_restore.rs              # 記録を外して当て直す（スコープ 1 つ）
├── state_memory.rs               # 今の記録・覚える変化・戻す・知らせ（ScopeStates の子）
├── actor_initial.rs              # 最初の姿に戻す腕と、記録に関わる SerikoSink の口
└── actor_memory_tests.rs         # 起動・差し替え・操作・最初の姿を受信箱から（actor_initial.rs の分も）
crates/areka-session/src/         # 同じく *_tests.rs を置く
├── dress_memory.rs               # 置き場の決め方・起動の記録・入れ直した後の読み直し
└── dress_memory_write.rs         # 汲み出しの系・まとめ・読み直して重ねる・降ろした後の書き
crates/areka-runtime/src/         # 同じく *_tests.rs を置く
└── dress_read.rs                 # 置き場の型・記録の読み・書けるかの確かめ（起動・差し替え・入れ直しが使う）
crates/areka/src/
├── menu/dress_initial_item.rs    # 「最初の姿に戻す」の項目（と *_tests.rs）
└── runtime_tests/dress_memory_tests.rs   # 操作から次の起動まで通すテスト
```

### 変えるファイル

| ファイル（今の行数） | 変えること |
|---|---|
| `sylphya/persist/mod.rs`（395）・`keytable.rs`（272） | `PersistKey::Dressup { scope: u32 }` と正規名の往復、`file("areka.dressup.scope(*).record")` の 1 行 |
| `sylphya/actor.rs`（642）・`guardian.rs`（523） | `SylphyaMsg::PersistWriteAt` と `Effect` の同名、`SylphyaPublisher::persist_write_at`、番人の腕 1 つ |
| `seriko/state.rs`（919） | モジュールの宣言・欄 1 つ・`new` の初期値。約 5 行 |
| `seriko/state_hover.rs`（138） | `publish_worn` から「既定と違うスコープ」と「初期状態のスコープ」の写しも出す |
| `seriko/actor.rs`（791） | `spawn_seriko_with_memory`（`spawn_seriko` は記録なしで呼ぶだけにする）、`SerikoMsg` に 2 種類、`SerikoReplace::Shell` に欄 `dress`、差し替えの腕に数行 |
| `seriko/actor_bind.rs`（123） | 上流が切り出す「当てて記録して出す」部分で、当てた後に `note_dress` を呼ぶ |
| `seriko/actor_sink.rs`（212）・`lib.rs`（93） | 写しの欄、宣言と再公開 |
| `runtime/lib.rs`（821） | `prepare_runtime` から資産づくりを `load_runtime_assets` へ分け、残りが `DressMemory` を引数で受けて seriko へ渡す。知らせの線を作り、受け手を `RuntimeOutcome` で返す |
| `runtime/switch_assets.rs`（382）・`Cargo.toml` | `SwitchBuildRequest::Shell` に置き場、`SwapBuilt::Shell` に読んだ記録。`build_shell` の終わりで読む。`areka-user-data` をいつも付く依存にする |
| `crates/areka-user-data/src/establish.rs`（514）・`lib.rs`（336）・`session/write_failure.rs`（288） | 書けるかの確かめ `probe_dir` を `write_failure.rs` から `establish.rs` へ移して公開する。中身は変えず、今の呼び手 `check_boot_dirs` は移した先を呼ぶ。`probe_dir` だけを見る 2 つのテストも一緒に移す |
| `runtime/frame/switch.rs`（937） | `split` で欄を移す 2 行 |
| `runtime/shell_carry.rs`（441） | 着せ替えを控えたスコープの番号を、3 つの並びで返す関数 |
| `runtime/dress_source.rs`（上流が作る） | `reset_by_user`。`change_by_user` の隣 |
| `session/lib.rs`（183）・`alert.rs`（549）・`Cargo.toml` | 宣言・語「着せ替え」・`areka-seriko` をいつも付く依存にする |
| `session/ghost_switch_between.rs`（115） | `CarriedDress` を置いて消す |
| `session/shell_balloon_switch.rs`（491） | 依頼に置き場を載せる |
| `session/ghost_session.rs`（801）・`ghost_session_handle.rs`（224）・`seat_reaper.rs`（257） | `boot_wired` が、資産づくりの後に `boot_dress` を呼んで渡す。線の欄を 3 つの型で運び、`finish` で汲む。系の登録 1 行 |
| `areka/src/install/desk.rs`（857） | `record_installed` から 1 行 |
| `areka/src/menu/dressup_frame.rs`（`popup-menu-shell-look` が作る） | 子の末尾に区切り線と項目を足す |

**1,000 行の上限**: `state.rs` と `switch.rs` は上流 2 本も足す。着手の時に数え直す。`state.rs` が越えそうなら、窓の知らせと舞台の写し（`note_stage`・`stage_slots`・`StageView`）を `state_stage.rs` へ移す。`switch.rs` が越えそうなら、`split` を `frame/switch_split.rs` へ移す。どちらも動きを変えない移動だけを 1 つのコミットにする。

**テストの直し**: `SerikoReplace::Shell` を組む所（seriko のテスト 5 ファイル）と、`SwapBuilt::Shell`・`SwitchBuildRequest::Shell` を組む所に欄を足す。記録が無いときの期待（新しい既定に戻る）は変わらない。鍵を数え上げるテストは下の Testing Strategy に挙げた。

### 文書（実装のとき）

- `doc/compat-architecture.md` §8 には、次の 3 つを、起きる条件と見え方を付けて書く。①書けない場所に在るエイリアスのシェルでは覚えない（`warn!` が 1 件残る）。そこで「最初の姿に戻す」を選ぶと姿だけが戻り、前に書かれた記録が在れば、次の起動か読み直しでまた効く。②使っているシェルを `refresh,1` の書庫で入れ直しても、姿は次の読み直しか起動まで変わらない。入れている最中に着せ替えると、前の記録が残ることがある。③OS の終了の直前の着せ替えは、ほかの areka が同じ記憶を書いている間だけ、残らないことがある。
- `doc/compat-architecture.md` §8 のほかの分: M1〜M11 の決めと根拠と確かめの有無、番号を振り直した後の `\![reload,ghost]` では姿が違いうること、書く時が SSP と違いうること。「シェルを差し替えた後に…着せ替えは新しいシェルの `descript.txt` の既定に戻す」の行（382 行目）を「既定に記録を重ねる」に直し、定義点に `state_memory.rs` を足す。
- `dist/README.txt`（説明の引っ越しの後はマニュアルの章）: 「右クリックメニュー」に「最初の姿に戻す」、「記憶の置き場」にシェルごとの着せ替え、台本による着せ替えは残らないこと、「エイリアス」に書けないフォルダでは覚えないこと。鍵の名前は載せない。
- `doc/freeshell.md` 4 節: 最上位のシェルの着せ替えも、ゴーストごとに分かれることを 1 行。
- `.kiro/steering/structure.md`: `areka-session` の依存の文で、`areka-seriko` を「`test-support` でだけ付く」の並びから、いつも付く依存の並びへ移す。`areka-runtime` の依存の文でも `areka-user-data` を同じに移し、`areka-user-data` の節の「`areka-runtime`（`test-support` とテスト）」と、`probe_dir` を移すと変わる `open_dir_for_add` の使い手の文を直す。依存を替えるタスクで一緒に直す。
- 網羅台帳: 保存は ukadoc の項目に無いので、足す行と登記する `owner` は無い見込みである。実装を始めるときに、`assets.toml` の `bindgroup*.default` の 3 行の説明が「起動の姿はいつも既定」と読めないかを確かめ、直したら生成物を作り直す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1, 1.2, 1.9, 1.10 | 選んだ項目（姿が変わらなくても）と、排他で変わった項目を覚える | LiveRecord, DressRecord | `note_dress`・`settle_category` |
| 1.3, 1.4, 1.5 | 台本・hover・連れ・戻し・持ち越し・役者を覚えない | LiveRecord | `remembers`。比べるのは `worn_binds` |
| 1.6 | `mustselect` の断り | LiveRecord | `MustSelectKept` を除く |
| 1.7, 1.8 | 名前の無い定義・同名・字のまま | LiveRecord, DressRecord | `name_of` が `None` なら飛ばす。字を畳まない |
| 2.1, 2.2 | 選んだ時に書く・異常終了でも残る | WriteLine, WriteAt | 利用者の操作の流れ |
| 2.3, 2.6 | シェルごとの置き場 | MemoryRead | `shell_memory_root` |
| 2.4 | 途中の操作は当てたシェルへ | LiveRecord, WriteAt | `DressWrite::root` |
| 2.5 | 書けなければ告知して終わる | WriteAt, WriteLine | 今の受け口・語「着せ替え」 |
| 2.7 | 後から書いた方が残る | WriteAt | 1 スコープ 1 鍵・今の錠 |
| 2.8 | 読み取りだけの走り | MemoryRead, WriteAt | 今の控え `held`。確かめを飛ばす |
| 2.9, 2.10 | 更新で残る・削除で消える・入れ直しで戻る | MemoryRead | 置き場の決まりのまま。作業なし・テストのみ |
| 2.11 | `refresh,1` の入れ直し | MemoryRead | `reread_installed`・起動の読み |
| 2.12 | 書けないエイリアスのシェル | MemoryRead, LiveRecord | `saving` |
| 3.1, 3.9 | 起動で戻す・最初の台本より前 | BootRestore | `spawn_seriko_with_memory` |
| 3.2, 3.3 | 切り替え・読み直しで戻す | SwapRestore | `SerikoReplace::Shell` の欄 `dress` |
| 3.4 | 持ち越しが在れば重ねない | BootRestore | `carried` |
| 3.5 | SHIORI だけの読み直し | — | seriko が残るので触らない |
| 3.6 | `OnDressupChanged` を送らない | LiveRecord | 戻す時に上流の控えを呼ばない |
| 3.7 | 一覧は戻した後の値 | BootRestore, SwapRestore | 受信箱の順 |
| 3.8 | 最初から戻した姿 | BootRestore, SwapRestore | スレッドを起こす前・`Rebased` の前 |
| 3.10, 3.11 | 失敗では変えない・記録なしで警告しない | SwapRestore, MemoryRead | `commit` の前は渡さない・「記録なし」 |
| 3.12 | 姿の無いスコープも戻す | BootRestore, SwapRestore | 全スコープ・バルーンの差し替えの後 |
| 4.1, 4.2, 4.7 | 記録か既定・無い名前を飛ばす・名前で引く | RestorePlan | `restore_scope`・`NameGone` |
| 4.3 | 使えない記録を操作の時に消す | DressRecord, LiveRecord | `drop_unusable` |
| 4.4, 4.5, 4.6 | 選び方の決まり | DressRecord, RestorePlan | `drop_unusable` と `apply_named_bind` |
| 4.8 | 連れは今の定義から | RestorePlan | `worn_binds` だけに入れる |
| 4.9 | 定義を読めない | BootRestore, SwapRestore | 資産の失敗では `boot_dress` も読みも通らない |
| 5.1, 5.2, 5.3 | 壊れた値 | MemoryRead, LiveRecord | 状態の表の「壊れている」 |
| 5.4, 5.5 | 開けないファイル・メッセージボックスなし | MemoryRead | 「分からない」・ログだけ |
| 5.6, 5.7 | 読み直して重ねる・読めなければ上書きしない | WriteLine | `DressChangeKind::Merge`・`settle_write` |
| 6.1, 6.2, 6.4 | 記録を消し、既定の姿にする | InitialArm | `send_initial_dress` |
| 6.3 | 1 つの知らせの組 | InitialArm | `DressCause::User`・`reset_by_user` |
| 6.5, 6.6, 6.7 | 項目の位置・選べるか・隠す | InitialItem | `dress_altered`・枠の中に置く |
| 7.1 | `--offline-dump` | — | `DressMemory` を渡さない。作業なし・テストのみ |
| 7.2, 7.3 | 合成シェル | LiveRecord, RestorePlan | 「上流との合わせ方」 |
| 7.4 | 役者の登場 | LiveRecord | 原因が `Silent`・既定は生のまま |
| 7.5 | 名前での書きを断る | DressKey | `Refusal::FixedWriterOnly` |
| 8.1, 8.3 | 戻した記録・違う姿の理由 | LiveRecord, RestorePlan | ログの表 |
| 8.2 | 書いた・消した記録 | WriteLine | ログの表 |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6 | SSP の測り | — | 仮の答えと直す所・最初のタスク |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6 | テスト・説明・§8 | — | Testing Strategy・文書の一覧 |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 |
|---|---|---|---|---|
| DressKey（`persist/mod.rs`・`keytable.rs`） | sylphya | 鍵と名前での断り | 7.5 | なし |
| WriteAt（`actor.rs`・`guardian.rs`） | sylphya | 置き場を名指しする書き | 2.1, 2.4〜2.8 | 番人の列（P0） |
| DressRecord（`dress_record.rs`） | seriko・純粋 | 記録の型・値の形・手入れ | 1.1, 1.8, 1.10, 4.3, 4.4, 5.1, 5.6 | なし |
| RestorePlan（`dress_restore.rs`） | seriko | 1 スコープを戻す | 4.1〜4.8, 8.3 | `BindResolver`・`apply_named_bind`（P0） |
| LiveRecord（`state_memory.rs`） | seriko | 今の記録・覚える・知らせる | 1.1〜1.10, 2.4, 3.6, 4.3, 4.4, 5.2, 5.3, 8.1 | 上の 2 つ・`DressCause`（P0） |
| BootRestore・SwapRestore（`actor.rs`） | seriko | 戻す時 | 3.1〜3.12 | LiveRecord（P0） |
| InitialArm（`actor_initial.rs`・`dress_source.rs`） | seriko・runtime | 最初の姿に戻す | 6.1〜6.4 | ToldDress・`DressTouched`（P0） |
| MemoryRead（`dress_memory.rs`・`runtime/dress_read.rs`） | session・runtime | 置き場（session）・読みと確かめ（runtime） | 2.3, 2.6, 2.8〜2.12, 5.1, 5.4 | `try_load_scope`・`shell_tier`・`probe_dir`（P0） |
| WriteLine（`dress_memory_write.rs`） | session | 汲んで書く・降ろした後の書き | 2.1, 2.5, 5.6, 5.7, 8.2 | WriteAt・`WriteFailureTx`（P0） |
| InitialItem（`dress_initial_item.rs`） | areka | メニューの項目 | 6.5〜6.7 | `popup-menu-shell-look`（P0） |

### sylphya

```rust
/// SylphyaMsg の 1 種類。層の今の置き場によらず、`root` のファイルへ書く。
PersistWriteAt { scope: PersistScope, root: PathBuf,
                 puts: Vec<(PersistKey, String)>, removes: Vec<PersistKey> }
// SylphyaPublisher::persist_write_at も同じ 4 つを受ける。
```

- 番人は、渡された `root` で `FileWrite` を作り、今と同じ列へ入れる。錠の待ち・控え・失敗の受け口・`Close` の時の片付けは今のまま効く。
- 鍵の正規名は `areka.dressup.scope(ID).record` である。表の行は `file(…)` なので、名前での書きはほかの記憶と同じに `FixedWriterOnly` で断られる。
- 古い `sylphya.toml` の取り込みは触らない。その頃の areka は着せ替えを書いていない。

### seriko

#### DressRecord（`dress_record.rs`）

```rust
pub struct RecordedItem { pub category: String, pub part: String, pub on: bool }

/// スコープ 1 つの記録。着た順に並び、同じ名前は 1 件だけ持つ。
pub struct DressRecord(Vec<RecordedItem>);

/// スコープ 1 つの、今のシェルに在る名前と、`multiple` のカテゴリ。
/// `complete` が偽なら、読めなかった相手が在って名前がそろっていない（合成シェルだけ・7.3）。
pub struct DressNames { pub parts: BTreeSet<(String, String)>, pub multiple: BTreeSet<String>, pub complete: bool }

/// 使わなかった理由。名前が無い（4.2）・着たパーツが無い（4.4）・後の物に外された（4.5）・記録に無い既定を外した（4.5）・断られた（4.6）
pub enum RestoreSkip { NameGone, WornPartGone, OnlyLastWorn, DefaultTakenOff, MustSelectKept }

impl DressRecord {
    /// 同じ名前の前の 1 件を消して、末尾へ足す。
    pub fn note(&mut self, item: RecordedItem);
    /// `later` の項目を順に `note` する。
    pub fn overlay(&mut self, later: &DressRecord);
    /// 使えない記録を外す。戻す時・操作を入れる前・読み直して重ねる時が、同じ関数を使う。
    pub fn drop_unusable(&mut self, known: &DressNames) -> Vec<(RecordedItem, RestoreSkip)>;
    /// `category` の「着た」のうち `worn` に無い物を「脱いだ」に直す。
    pub fn settle_category(&mut self, category: &str, worn: &BTreeSet<String>);
    /// 読んだ記録に、読めなかった間の操作を重ねる。差し替えの合流と `Merge` が同じ物を使う。
    pub fn merge_later(&mut self, later: &DressRecord, known: &DressNames);
    pub fn items(&self) -> &[RecordedItem];
    pub fn to_value(&self) -> String;
    pub fn parse(value: &str) -> Result<DressRecord, DressRecordError>;
}
```

`drop_unusable` は次の 2 つをこの順に外す。

1. 今のシェルに無い名前（`NameGone`）。
2. 複数を選べないカテゴリに着た記録が在ったのに、1 で 1 つも残らなくなったときの、そのカテゴリの残りの記録（`WornPartGone`）。「脱いだ」だけを残すと、何も着ていない姿になる。

`merge_later` は、次の順で重ねる。

1. 読んだ記録に `drop_unusable` を当てる。
2. `later` に出るカテゴリのうち複数を選べない物では、読んだ「着た」を「脱いだ」に直す。その間に何を着ていたかは `later` が全部持っている。
3. `later` を `overlay` する。

例: 読めなかったファイルに「水着を着た」が在り、姿は既定の制服だった。利用者がコートを着て脱いだ。2 が無いと、水着の「着た」が残って次に戻る。

`DressNames::complete` が偽のときは、`drop_unusable` は何も外さない。カテゴリの手入れは、分かっている `multiple` で行う。

値の形と読みの厳しさは Data Models に書いた。`overlay` は同じ物を 2 度重ねても結果が変わらない。読み直しの合流はこれに頼る。

#### RestorePlan（`dress_restore.rs`）

```rust
pub(crate) struct Restored { pub worn: Vec<RecordedItem>, pub shed: Vec<RecordedItem>,
                             pub skipped: Vec<(RecordedItem, RestoreSkip)> }
/// 前提: `scope` は生の既定の姿で、シェルの面のコマが無い。
pub(crate) fn restore_scope(
    states: &mut ScopeStates, resolver: &BindResolver, scope: &ActorKey, record: &DressRecord,
) -> Restored;
```

1. `drop_unusable` を記録の写しに当てる。
2. 残りを着た順に `apply_named_bind` で当てる。返る表示の指令は捨てる。
3. 結果が既定と同じ組なら、`dynamic_binds` から外す。外した後は `recompute_visible` と `publish_worn` を呼ぶ（ふだんは `commit_bind` が受け持つ）。
4. `worn`・`shed`・外した理由は、当てた時の返り値でなく、**最後の組と記録を比べて**決める。途中で断られても、最後の組が記録のとおりなら理由を残さない。

| 例（どれも複数を選べない「服」） | 当て方 | 結果 |
|---|---|---|
| 脱いだ制服・着た水着。更新で `default,1` のコートが増えた | 制服を外す → 水着を着る（排他でコートも外れる） | 水着だけ |
| `multiple` のころに着た水着と上着 | 水着 → 上着の順に排他で置き換わる | 上着だけ |
| `mustselect` で、脱いだ制服だけ | 今着ている `mustselect` の脱衣は断られる | 制服のまま |
| 着た水着が無くなった | 段 1 でカテゴリごと外す | 既定の制服 |

4 が要るのは `mustselect` のためである。「制服を脱いだ・水着を着た」という普通の記録でも、着た順に当てると、制服の脱衣は 1 度断られ、次の水着の排他で外れる。返り値を見ると、起動のたびに `mustselect_kept` の警告が出てしまう。

排他と断り（4.5・4.6）は、`apply_named_bind` がもともと持つ決まりから出る。`mustselect` のカテゴリに既定も記録も無いときに何も着せないのも、今と同じである。

#### LiveRecord（`state_memory.rs`）

```rust
/// 置き場 1 つを読んだ結果。`areka-runtime` の `read_memory` が作る。
pub struct DressMemory {
    pub root: PathBuf,
    /// ログの欄（ゴーストとシェルのフォルダ名）。
    pub label: DressLabel,
    /// 偽なら、この走りでは覚えない（2.12）。
    pub saving: bool,
    pub stored: StoredDress,
    /// 起動で記録を重ねないスコープ。差し替えでは空。
    pub carried: BTreeSet<ActorKey>,
}
pub enum StoredDress { Read(BTreeMap<ActorKey, StoredScope>), Unread }
pub enum StoredScope { Record(DressRecord), Corrupt }

/// 1 スコープの書き 1 件。いつもそのスコープの全体を表す。
pub struct DressWrite { pub root: PathBuf, pub label: DressLabel, pub scope: u32,
                        pub change: DressChangeKind, pub noted: Vec<RecordedItem> /* ログ用 */ }
pub enum DressChangeKind {
    Put(DressRecord),
    Remove,
    /// 読めなかったファイルへ重ねる。`later` は、読めなかった時からの操作の全部。
    Merge { later: DressRecord, known: DressNames },
}
pub type DressReporter = Box<dyn Fn(DressWrite) + Send>;

/// 記録に入れる変化か。M1〜M3 の測りで変わるのはここだけ。`recorded` は、その項目が既に記録に在るか。
pub(crate) fn remembers(cause: DressCause, recorded: bool) -> bool;  // 今は cause == User

impl ScopeStates {
    pub(crate) fn install_memory(&mut self, memory: DressMemory, resolver: &BindResolver);
    /// 記録に在って `keep` に無いスコープへ戻す（バルーンの差し替えの後）。
    pub(crate) fn restore_unkept(&mut self, keep: &BTreeSet<ActorKey>, resolver: &BindResolver);
    /// 操作を当てた直後に呼ぶ。`before` は当てる前の `worn_binds`。
    pub(crate) fn note_dress(&mut self, resolver: &BindResolver, scope: &ActorKey,
        cause: DressCause, before: &BindSet, applied: &[AppliedBind]);
    pub(crate) fn forget_record(&mut self, scope: &ActorKey);
}
```

**`note_dress` が入れる項目**は、次の 2 つをこの順に並べた物である。

1. 当てる前後の `worn_binds` の差を名前にした物。脱いだ項目が先、着た項目が後。名前の引けない番号は飛ばす。
2. 当てた項目のうち、結果が `Applied` の物。姿が変わったかは見ない。最後に置くので、選んだ項目がいちばん新しくなる。

前後の差だけでは、台本が先に着せた水着を利用者が選び直した時に何も入らない（1.9）。2 はそのための決まりで、`MustSelectKept`・`NotFound`・`NoNamespace` は入れない（1.6）。

`mustselect` の選び直しは、合図の形で結果が変わる。メニューが「反対に替える」で送ると、今着ているパーツでは「脱ぐ」になって断られ、何も入らない。「着る」で送れば 2 で入る。**`mustselect` のカテゴリは、メニューが `on = Some(true)` で送ることを前提にする**（仮定の表の P4）。

**入れる前後の手入れ**は、次の順で行う。

1. 入れる前に、`drop_unusable` を記録に当てる（4.3）。入れた後に当てると、いま脱いだ項目まで消えうる。
2. 上の項目を入れる。
3. 選んだ項目のカテゴリが複数を選べないなら、`settle_category` で、今着ていない物の「着た」を「脱いだ」に直す。

| 例（どれも複数を選べない「服」・既定は制服） | 手入れが無いと | 手入れの後 |
|---|---|---|
| 制服 → 水着を選ぶ。更新で水着が消える。帽子をかぶる | 「制服を脱いだ」だけが残り、次の起動で何も着ていない | 1 で服の記録が全部消え、制服と帽子になる |
| 水着を選ぶ。台本が私服に替える。制服を選び、脱ぐ | 差に水着が出ないので「水着を着た」が残り、次の起動で水着になる | 3 で水着が「脱いだ」になり、服は何も着ない。利用者が最後に見た姿と同じ |

手入れの後に、`saving` が真なら知らせを 1 件送る。`saving` が偽なら、記録も変えない。`remembers` が真になりえない原因では、前後の写しも作らずに戻る。台本の `\![bind]` の費用は増えない。

**`install_memory`** は、起動と差し替えの両方で使う。置き場を今と比べ、上の「シェルの切り替えと読み直し」の決まりで記録を選び、`carried` 以外の全部のスコープへ `restore_scope` を当て、`info!` を 1 スコープ 1 件残し、写しを出す。

**置き場の比べ方**: seriko は `PathBuf` の等しさで比べる。同じシェルの道でも、`descript.txt` か `master` から来た字と、目録から来たディスクの字とで、大文字と小文字が違いうる。違ったままだと、同じシェルの読み直しを「違う置き場」と見て、待つ間に選んだ分を失う。読み取りだけの走りの控えも、置き場の字をそのまま鍵にするので引けない。そのため、`place_of` が、使ったことのある置き場を World の資源 `DressRoots` に覚え、`same_root` で同じと分かれば最初の字を返す。seriko と番人へ渡る字は、1 つのシェルにいつも 1 つになる。

#### 起動と差し替え（`actor.rs`）

```rust
pub struct SerikoMemory { pub memory: DressMemory, pub report: DressReporter }
pub fn spawn_seriko_with_memory<O>(
    resolver: SurfaceResolver, static_binds: DefaultBinds, bind_resolver: BindResolver,
    loop_config: SerikoLoopConfig, out: O, memory: Option<SerikoMemory>,
) -> (SerikoSink, ActorHandle);
// SerikoReplace::Shell { …, dress: Option<DressMemory> }
// SerikoMsg::DressMemory(Box<DressMemory>)              入れ直した後の読み直し。姿は変えない
// SerikoMsg::InitialDress { scope: ActorKey, at: TimePoint }
```

- `spawn_seriko` の署名は変えない。50 か所を超える呼び手に触らない。
- `dress` が `None` の差し替え（依頼に置き場の無いテスト）では、記録を外して既定にする。
- 入れ直した後の `DressMemory` は、置き場が今と同じときだけ受け取り、`saving` は前のままにする。

#### InitialArm（`actor_initial.rs`・`dress_source.rs`）

```rust
impl SerikoSink {
    pub fn send_initial_dress(&self, scope: ActorKey, at: TimePoint) -> bool;
    pub fn send_dress_memory(&self, memory: DressMemory) -> bool;
    /// 記録が在るか分からないか、着せ替えが既定と違う（「最初の姿に戻す」を選べる）。
    pub fn dress_altered(&self, scope: u32) -> bool;
}
/// runtime: `change_by_user` の隣。seriko へ送ってから `DressTouched` を kanade へ送る。
pub fn reset_by_user(world: &World, seat: GhostSeatId, scope: u32) -> bool;
```

- 腕は、着せ替えの腕と同じ前後の処理（`catch_up`・`before_dressing`・`note_dressed`）で挟む。その内側で、上流の `dress_begins`・`dress_ended` を `User` で 1 回だけ呼ぶ。スコープの組を既定で置き換えて `dynamic_binds` から外し、`recompute_visible`・`publish_worn` を呼び、表示中なら `show_visible` で 1 回だけ出す。その後に記録を消す。知らせは、脱いだ項目と着た項目が入った 1 つの組になる。変わらなければ、上流の決まりで何も届かない。
- 項目ごとに当てないのは、`mustselect` の脱衣が断られ、台本で着せた分が残るからである。
- 姿が既に既定でも、記録（壊れた物を含む）が在れば消して `Remove` を送る。「分からない」のときも `Remove` を送る。消した後は「記録なし」なので、次の操作は `Put` になり、前の記録は読み直されない。
- `saving` が偽のときは姿だけを戻す。ファイルの記録は消せないので残り、次に戻す時に効く。`warn!` を 1 件残す。
- `dress_altered` は、`WornBinds` と同じ形の写し（スコープの集まり）を読む。着ている組か記録が変わるたびに seriko が書き、「分からない」スコープはいつも含む。メニューの供給関数は `&World` から `areka_interface::seat_ghost::seat_seriko` で送り手を引ける。

### areka-runtime

```rust
/// 起動の資産（今の `prepare_runtime` の前半が作る物）。まだどのアクターも起こしていない。
pub struct RuntimeAssets { /* BootAssets・ComposeMode・スコープを後から足す材料 ScopeSources */ }
impl RuntimeAssets {
    /// 起動で読んだシェルのフォルダ。
    pub fn shell_dir(&self) -> Option<&Path>;
    /// 起動で読んだシェルが合成シェルか（資産が持つ借り口の表 `Lenders::is_composite` から答える）。
    pub fn composite(&self) -> bool;
}
/// 資産を作る。失敗は今と同じに記録して `None`。引数は今の `prepare_runtime` と同じ。
pub fn load_runtime_assets(
    inputs: &RuntimeInputs, scopes: &[u32], author_dpi: AuthorDpi, shell: Option<&str>, default_surfaces: &DefaultSurfaces,
) -> Option<RuntimeAssets>;
/// 線を作り、seriko を起こす。記録を使わない起動では `dress` が `None`。
pub fn prepare_runtime(assets: RuntimeAssets, dress: Option<DressMemory>) -> PreparedRuntime;

// dress_read.rs
/// 記録の置き場 1 つ。`areka-session` の `place_of` が作り、値で渡す。
#[derive(Clone)]
pub struct DressPlace { pub root: PathBuf, pub alias: bool, pub label: DressLabel }
/// 記録を読み、書けるかを確かめる。スレッドを選ばない。起動と入れ直しは UI、差し替えは背景で呼ぶ。`carried` は空で返す。
pub fn read_memory(place: &DressPlace, backend: &Arc<dyn StoreBackend>) -> DressMemory;
// SwitchBuildRequest::Shell { …, dress: Option<DressPlace> }
// SwapBuilt::Shell { …, dress: Option<DressMemory> }
```

差し替えでは、`build_shell` が、資産・配置の値・位置の記憶のすべてができた後に、依頼の `dress` を `read_memory` に 1 回渡し、結果を `SwapBuilt::Shell` に入れる。置き場の口は、位置の記憶の読み（`load_restored_state`）と同じ `fs_backend()` を使う。資産を作れなければ、読む前に失敗で戻る。

`shell_dir` は、資産が今も持つ `ShellWorldSource::shell_dir` を返す。資産づくりと seriko の起動の間に在るのは `boot_dress` だけなので、起動の順は変わらない。記録は seriko を起こす前に値で渡り、`areka-runtime` が上の層を呼ぶ所は増えない。`prepare_runtime` を呼ぶ今のテストは、2 つの関数を続けて呼ぶ形に直す。

`areka-session` の `boot_wired` の並び:

```rust
let assets = areka_runtime::load_runtime_assets(&wiring, &descript.scopes, descript.author_dpi, shell, &descript.default_surfaces)
    .ok_or(BootWiringFailed)?;
let shell_dir = assets.shell_dir().map(Path::to_path_buf);
let composite = assets.composite();
let dress = shell_dir.and_then(|dir| dress_memory::boot_dress(world, &ghost_dir, &dir, &descript.scopes, composite));
let prepared = areka_runtime::prepare_runtime(assets, dress);
// 続く boot_runtime と finish は今のまま
```

### areka-session

#### MemoryRead（`dress_memory.rs` と `areka-runtime` の `dress_read.rs`）

置き場を決めるのは `dress_memory.rs`、読みと確かめは上の `read_memory` である。

```rust
pub(crate) fn place_of(world: &mut World, ghost_dir: &Path, shell_dir: &Path) -> DressPlace;
/// `place_of` → `read_memory` の順に呼び、`carried` を入れて返す。`composite` は、起こすシェルが合成シェルか。
pub(crate) fn boot_dress(world: &mut World, ghost_dir: &Path, shell_dir: &Path, scopes: &[u32], composite: bool) -> Option<DressMemory>;
/// 入れ直したシェルを使っている席の記録を読み直して seriko へ渡す。
pub fn reread_installed(world: &mut World, ghost_folder: &str, shell_folder: &str);
```

- 置き場は `shell_memory_root`、エイリアスかは `shell_tier(…) == ShellTier::Alias` で決める。`layer_root` は呼ぶたびに `shared_shell_in_use` を残すので使わない。
- 読みは `try_load_scope`。`None` なら「分からない」、鍵が無ければ「記録なし」、値を読み取れなければ `error!` を残して「壊れている」にする。
- **書けるかの確かめ**: エイリアスのシェルで、`withholds(root)` が偽のときだけ、読みと同じスレッドで `areka_user_data::probe_dir` を 1 回呼ぶ。この確かめはファイルもフォルダも作らない。失敗なら `saving` を偽にし、`warn!` を残す。ほかの種類のシェルと、読み取りだけの走りでは確かめず、`saving` は真にする。
- 確かめを通った後の書きの失敗は、エイリアスのシェルでも今の決まりどおり終わる。「使い始め」は、起動と、別のシェルから切り替えた時である。同じシェルの読み直しでは前の判定を保ち、離れて戻れば確かめ直す。

#### WriteLine（`dress_memory_write.rs`）

```rust
/// セッションが持つ線。`failures` は今の受け口の写し。
pub(crate) struct DressLine { writes: Receiver<DressWrite>, failures: Option<Sender<PersistFailure>> }
/// Update の系。席ごとに、送り手が引ければ線を汲んで投函する。
pub(crate) fn drain_system(world: &mut World);
impl DressLine {
    /// 降ろした後に、残りを `coalesce` と `settle_write` に通し、`save_scope`・`remove_scope_keys` で直に書く。
    pub(crate) fn save_rest(self, backend: &Arc<dyn StoreBackend>);
}
/// 置き場とスコープごとに最後の 1 件。`noted` はつなぐ。
pub(crate) fn coalesce(writes: Vec<DressWrite>) -> Vec<DressWrite>;
/// 書く値にする。`Merge` はここで読み直す。
pub(crate) fn settle_write(write: DressWrite, backend: &Arc<dyn StoreBackend>)
    -> Result<SettledWrite, PersistFailure>;
```

`settle_write` の `Merge` は、そのファイルを `try_load_scope` で読み直す。

| 読み直しの結果 | すること |
|---|---|
| 読めた・記録が在る | `merge_later` で `later` を重ねて書く |
| 読めた・記録が無いか壊れている | `later` を書く |
| 読めない | 書かずに、理由 `Unusable` の `PersistFailure`（層＝シェル・置き場・鍵）を受け口へ送る。今の告知を出して終わる |
| 読めない・読み取りだけの走り | `later` だけを控えへ入れる。ファイルは変わらない |

`later` は、読めなかった時からの操作の全部である。1 件目の書きが番人の列に残っているうちに 2 件目が来て古いファイルを読んでも、2 件目が 1 件目を含むので失われない。seriko へ読めた結果を返す道は要らない。読み直せても、今の姿は変えない。前の記録の姿は、次に戻す時から出る。

読み直しは錠を最大 1 秒待つ。UI のスレッドで待つのは、読めなかったシェルで着せ替えた時だけである。

### areka（メニュー）

`dress_initial_item.rs` は、`initial_item(world, ctx) -> MenuItem` を 1 つ持つ。名前は「最初の姿に戻す」、`caption_resource` は無し、選べるかは `dress_altered`、動作は `reset_by_user` である。着せ替えの枠が、子の並びの末尾に区切り線とこの項目を足す。枠が出ないシェルではこの項目も出ない（6.7）。見出しが選べないシェルでは、この項目も選べない。まれなので、見出しの側は変えない（6.6）。送り手が引けない席では選べない。

## Data Models

**鍵**: `areka.dressup.scope(ID).record`（層＝シェル）。1 スコープに 1 つ。記録が空のスコープには鍵を置かない。

**値**: 1 行目が形の版、2 行目からが 1 項目 1 行で、着た順に並ぶ。

```
1
0,服,制服
1,服,水着
1,頭,帽子
```

- 欄は「着たら `1`・脱いだら `0`」「カテゴリ名」「パーツ名」で、カンマで区切る。
- **字の逃がしは要らない**。2 つの名前は、`descript.txt` の 1 行をカンマで分けて前後の空白を除いた物（`areka-parsers` の `parse_bindgroup_name`）なので、カンマも改行も含まない。`note` は、空か、カンマか改行を含む名前を `error!` を残して入れない。ふだんは起きない。
- **読みは厳しくする**。版が `1` でない・行の欄が 3 つでない・1 欄目が `0` でも `1` でもない・名前が空・同じ名前が 2 度出る・項目が 1 つも無い、のどれかなら、そのスコープの値の全部を「壊れている」とする。一部だけを読むと、制服を脱いだ行だけが残って何も着ない姿になりうる。
- 後の版の areka が書いた値も「壊れている」になる。版を戻した areka で着せ替えなければ、値は残る。

## 上流との合わせ方

`dressup-change-events` と着せ替えのメニューは、先に着地させる（要件の Adjacent expectations）。残りは順が決まっていない。**後から着地する側が、つなぐ部分を足す。**

| spec | 向こうが先 | この spec が先 |
|---|---|---|
| `dressup-change-events` | 前提。`actor_bind.rs` の分けた後半に `note_dress` を差し込む。`DressCause` をそのまま使う。戻す時は `dress_begins`・`dress_ended` を呼ばないので、控えは増えない。差し替えでは、向こうの `take_told` が先頭に在る。一覧（`FreshList`・`SendList`）は戻した後に受信箱へ入る | 起きない。先に始めるなら、利用者の操作の受け口も差し込む所も無いので、開発者に報告する |
| `composite-shell` | 下の 5 点をこの spec が足す | 下の 5 点を向こうが足す。値の形と鍵は変わらない |
| `actor-enter`（brief だけ） | `ScopeDress` の出し入れは `note_dress` を通らない。登場の「シェルの初期状態」は生の `static_binds` を使う。最初に登場した役者は、今の組をそのまま持つ | 向こうの設計がこれに従う。出し入れの後に写しを出す |
| `shell-descript-default-surface` | `SerikoReplace::Shell` に欄 `naming_defaults` が在る。隣に `dress` を足し、`Replace` の腕では記録を戻した後に面の戻り先を決める順を保つ。383 行には 1 文を足す | 同じ欄と行を向こうが直す。この spec が先に 383 行を直すことはしない |
| `shell-companion-balloon` | 後始末は `frame/switch_finish.rs` に移っている。`split` は `switch.rs` に残るので、足す所は同じ | 同じ |
| `double-boot-guard` | 触らない。2 つ立ったときは、スコープごとに後から書いた方が残る | 同じ |

合成シェルでつなぐ 5 点:

1. **名前の有無**（7.3）: `drop_unusable` が引く名前を、自前とすべての借り口の和にする。読めなかった相手（`shell_lender_missing`）が 1 つでも在れば、`complete` を偽にして、無い名前も記録に残す。戻す時だけ、記録の写しから `WornPartGone` に当たるカテゴリも飛ばす。読めない相手の水着を着ていたときに、「制服を脱いだ」だけが効いて何も着ない姿になるのを防ぐためである。記録そのものは変えないので、相手が読めれば水着に戻る。
2. **複数を選べないか**: `drop_unusable` の 2 と `settle_category` は、その名前のカテゴリを持つ所のどれにも `multiple` が無いときだけ当てる。
3. **戻し方**: `restore_scope` の `apply_named_bind` は、向こうの設計で借り口が在れば `bind_lent.rs` へ分かれる。着た順に当て直すので、`ScopeDress` の `worn` と `notes` の両方ができる。`multiple` の借り口とそうでない借り口が混ざると、同じ組に戻らないことがある。
4. **覚える項目**: 名前ごとに「持ち主のどれかで着ているか」を操作の前後で比べ、変わった名前だけを入れる。`notes` に足した分は使わない。同じカテゴリの、着ていなかったパーツまで「脱いだ」で入るからである。当てた項目を足す決まり（1.9）は同じ。
5. **最初の姿と持ち越し**: `InitialArm` は `ScopeDress` を丸ごと既定に戻す。起こす時に外すスコープは、向こうの控え（`DressCarry` か `notes`）を持つスコープの全部にする（「ゴーストの読み直しと持ち越し」の表）。

置き場は合成シェル自身のフォルダから決まるので、相手の記録とは混ざらない（7.2）。

### `popup-menu-shell-look` に仮定すること

| 番号 | 仮定 | 無かったとき |
|---|---|---|
| P1 | 着せ替えのメニューの枠が在り、右クリックしたキャラクター（`MenuContext::scope`）の分を出す | この spec の実装を始めず、開発者に報告する。台本の分も覚えると決まったときだけ、メニューの項目を除いて先に進められる |
| P2 | `menu,hidden` のシェルでは枠を出さない | 向こうの不足として報告する。項目は枠の中に在るので、この spec では隠さない |
| P3 | サブメニューの子に区切り線を置ける（今の `MenuItem` と `plan.rs` の `convert` には無い） | この spec が `ItemBody` に区切り線を 1 種類足す。Win32 と WinUI の 2 つの出し方で確かめる |
| P4 | 選んだ時に `change_by_user` を呼ぶ。`mustselect` は `Some(true)`、ほかは今の印の反対を `Some(…)` で送る | `on` が `None` でも動く。`mustselect` の選び直しだけが記録に入らないので、メニューの側を直す |
| P5 | 項目は名前で並び、同じ名前は 1 つにまとまる | 番号で送っているなら、名前に直す |
| P6 | 子の並びを組む所が `dressup_frame.rs` の 1 か所で、末尾に足せる | 足す所を、向こうの着地した形に合わせる |

## 仮の答えと直す所

**M1〜M11 を SSP で測ることが、実装の最初のタスクである。** 台本の分の保存（M1・M2）を先に測る。 SSP の版・手順・結果と、操作の前後の `shell\profile` の写しをこのフォルダに残す。写しのゴーストを使う。

**M1 か M2 で、SSP が台本の分も保存していると分かったら、実装の担当者は記録を残して止まり、ほかのタスクへ進む前に開発者へ報告する。** M3・M5・M11 が外れたとき、または「要件の話し合いで決めたこと」と合わないときも、値を決める前に報告する。測れない項目は「未確認」と書く。

| 番号 | 仮の答えを持つ所 | 外れたら直す所 |
|---|---|---|
| M1 | `remembers` の `Script` | 下の「台本の分も覚えるとき」 |
| M2 | `remembers` の `Silent` | 同じ。加えて `Silent` を 2 つに分ける |
| M3 | `remembers` の `recorded` | `Script` のとき `recorded` を返す。記録に在る項目だけ、台本の値で置き換わる |
| M5 | `DressRecord` が触れた項目だけを持つこと | 全部を覚えるなら、`note_dress` が一覧の全項目を入れる。戻す計算と値の形は変わらない |
| M7 | `drop_unusable` と `apply_named_bind` | `drop_unusable` の 2 の 1 か所か、外す理由の表 |
| M8 | 戻す時に控えを呼ばないこと・戻す位置 | 一覧に入らないなら §8 に書くだけにする。イベントが届くなら、戻す時に上流の控えを呼ぶ形を開発者に報告して決める |
| M9 | 3 つの戻す時（起動・差し替え・`carried`） | 戻らない道だけ、`install_memory` を既定に置く形に替える |
| M4・M6・M10 | すぐ書くこと・名前で引くこと・`worn_binds` だけを比べること | 直さない。違いを §8 に書く |
| M11 | `dress_initial_item.rs` の名前と位置 | 名前・位置。設定の画面に在るなら、置き場所を開発者に報告して決める |

### 台本の分も覚えるとき

型・値の形・戻す計算・置き場は変わらない。変わるのは次の所である。

- **覚える決まり**: `remembers` の 1 行。M3 の答えもここに含まれる。M2 のときは、読み直しの持ち越し（`shell_carry::emit_binds`）と作者の `\![bind-noevent,…]` が同じ命令名で届くので、持ち越しの側を専用の `SerikoMsg` に替えて `DressCause` を 1 つ足す。
- **書く時**: ぱすたは台詞のたびに口や目を着せ直す。今の形のままだと、台詞の間ほぼ毎フレーム書く。`drain_system` に待ちを足し、最後の知らせから一定の時間だけ静かになってから書く。長さは開発者と決める。降ろす時の `save_rest` が残りを書くので、失うのは異常終了のときだけである。
- **台本の費用**: 台本の `\![bind]` のたびに、組の写しと比べが増える。割り当ての数を見るテスト（`alloc_talk_*_tests.rs`）で測る。
- **姿**: 最後の表情のパーツも残る。避けるかどうかは決めが要る。
- **文書とテスト**: 要件 1.3・1.4・2・7・10.3・10.5、テスト 6・17、説明の「台本による着せ替えは残らない」。メニューを待たずに始められる。

## Error Handling

新しいエラーの種類は無い。起動と切り替えの時に、メッセージボックスは出さない。

| 場面 | 扱い | ログ |
|---|---|---|
| 記録を戻した | — | `info!(dress_restored, ghost, shell, scope, worn, shed)` を 1 スコープ 1 件 |
| 名前が今のシェルに無い | その項目を飛ばす | `warn!(dress_restore_skipped, scope, category, part, reason = "name_gone")` |
| 記録と違う姿にした（4.4〜4.6） | 決まりのとおり | 同じ `warn!`。`reason` は `worn_part_gone`・`only_last_worn`・`default_taken_off`・`mustselect_kept` |
| 値を読み取れない | そのスコープは既定 | `error!(dress_record_corrupt, root, scope, reason)` |
| ファイルを読めない（起動・差し替え・入れ直した後） | 「分からない」にする。起動は続く | 今の `sylphya` の記録と、`warn!(dress_memory_unread, root)` |
| 記録を書くように頼んだ・消すように頼んだ | — | `info!(dress_record_saved, ghost, shell, scope, items, withheld)`・`info!(dress_record_removed, …)`。読み取りだけの走りでは `withheld = true` |
| 書けない・`Merge` の読み直しでも読めない | 上書きせず、今の告知を出し、終了コード 1 で終わる | 今の `error!(memory_write_failed)`。`what` は「着せ替え」 |
| エイリアスのシェルの置き場が書けない | この走りでは覚えない | `warn!(dress_memory_off, root, reason)` を使い始めに 1 件 |
| 上の状態で「最初の姿に戻す」 | 姿だけを戻す | `warn!(dress_record_kept, root, scope)` |
| UI の側の受け手が無い | 知らせを捨てる | `error!(dress_write_dropped, scope)`。seriko は続ける |

## Testing Strategy

画面・実物の SHIORI・実際の時刻は使わない。記憶は `MemBackend` か、`target\` の下の一時の置き場を使う。この章は計画で、テストはまだ書いていない。

### Unit Tests

1. `dress_record_tests.rs`: 値の往復（スコープの字を持たないこと、記号・空白・半角の大小の違う名前を含む）。同じ名前を 2 度入れると末尾の 1 件になる。Data Models の「壊れている」を 1 つずつ。同じ物を 2 度重ねても同じ。`merge_later` のコートの例と、`complete` が偽の場合。`drop_unusable` と `settle_category` の表（1.8、4.3、4.4、5.1、5.6、10.4）。
2. `dress_restore_tests.rs`（10.2 の表）: 番号だけの振り直し・削除・追加・`default` の変更・`multiple` から複数を選べないカテゴリへ・`mustselect` へ。RestorePlan の例の 4 行。理由の 5 種類。`mustselect` で「脱いだ制服・着た水着」を戻すと、`shed` に制服が入り、警告は 0 件。既定と同じ組なら `dynamic_binds` に残らない（4.1〜4.7、8.3）。
3. 同: `addid` の元だけを戻し、連れは今の定義で付く。`addid` の行を消すと付かない（4.8）。
4. `state_memory_tests.rs`・覚える: 着る・脱ぐ・排他・カテゴリの既定を脱ぐ・選び直し・`mustselect` の断り・`mustselect` を「着る」で選び直す・無い名前・名前の無い定義・同名の定義（1.1、1.2、1.6、1.7、1.9）。手入れの表の 2 つの例を、次の起動で戻した姿まで通す（制服 → 水着 → 更新で水着が消える → 帽子、水着 → 台本が私服 → 制服を着て脱ぐ）（1.1、1.10、4.3、4.4）。
5. 同・状態: 状態の表の 4 行 × 3 列。スコープ 0 が壊れていてもスコープ 1・2 は戻る。操作したスコープの使えない記録だけが消える（4.3、5.1〜5.4、6.1）。
6. 同・覚えない: `Script`・`Silent`・hover・連れ・戻し・`saving` が偽（1.3〜1.5、2.12）。利用者の後に台本が替えても、記録は利用者の値のまま。
7. `actor_memory_tests.rs`: 起こした直後の `worn_binds` の写しが戻した組である。最初の `Show` がその組を載せる（3.1、3.8、3.12）。`carried` のスコープは生の既定で、記録は持つ（3.4）。
8. 同・差し替え: `Rebased` が戻した組を運び、既定の組を 1 度も出さない（3.2、3.8）。同じ置き場では、読んだ物より後の操作が残る（3.3）。別の置き場では、差し替えの前の操作が前の置き場の札、後の操作が新しい札を持つ（2.4）。「分からない」の後に読めた差し替えで合流する。バルーンの差し替えの後も、窓の無いスコープの組が残る（3.12）。
9. 同・最初の姿: 台本で着せた分も消え、上流の `take_dress` が 1 組・`user` を返す。変わらなければ 0 件。ほかのスコープは変わらない。姿が既定で記録だけ在るときも `Remove` が出る（6.1〜6.4、6.6）。
10. sylphya: `persist_tests.rs` の往復、`keytable_tests.rs`（ファイルの行 23 → 24。数の入ったテストの名前も直す・`FIXED_WRITER_NAMES`・全部の鍵の `match`）、`table_rows_tests.rs`。`guardian_tests.rs` に、層を付け替えた後の `PersistWriteAt` が前の置き場へ入ること（2.4、7.5）。
11. `dress_memory_tests.rs`（session）: 3 種類のシェルの置き場。`dress_read_tests.rs`（runtime）: 「記録なし」と「分からない」の分け、書けないエイリアスのシェルで `saving` が偽になり、ゴーストの中のシェルでは確かめないこと、読み取りだけの走りで確かめないこと（2.3、2.6、2.12、5.4）。書けないフォルダは、今の `write_failure_probe_tests.rs` と同じ作り方をする。
12. `dress_memory_write_tests.rs`: 1 回の汲み出しで 1 スコープ 1 件、`Merge` の 4 行、消えた水着の例を `Merge` で行う、1 件目が書かれる前の 2 件目（2.7、5.6、5.7）。`alert_memory_write_tests.rs` の `remembered_text_covers_every_key`（2.5）。

### Integration Tests

13. `crates/areka/src/session_tests/` の `write_failure_sites_tests.rs` と `readonly_sites_tests.rs` の `KINDS` に「着せ替え」を足す（13 → 14）。書けなければ致命の机に届き、読み取りだけの走りではファイルが変わらない（2.5、2.8、8.2）。
14. `session/seat_reaper_tests.rs`: seriko が止まる間際の知らせが、番人の無い状態で書かれる。実行系の終了が失敗しても、届いている分は待たずに書かれる。書けなければ受け口に届く（2.1、2.5）。
15. `session/` の切り替えのテスト: 中止・取りやめ・失敗で記録が変わらない（3.10）。装着の失敗の後の操作が、新しいシェルの置き場に入る（2.4）。同じシェルを 2 つの席で使うと、スコープごとに後の方が残る（2.7）。
16. 綴り: 大小の違う字で起動・メニュー・読み直しをしても、`place_of` が同じ字を返す。同じシェルの読み直しを待つ間に選んだ分が残る。読み取りだけの走りで A → B → A と替えると、走りの間に選んだ姿が戻る（2.8）。
17. `runtime_tests/dress_memory_tests.rs`: Introduction の例（水着と帽子を選んで降ろし、起こす）を通し、起動の `OnNotifyDressupInfo` の値と、`OnDressupChanged` が 0 件であることを見る（3.1、3.6、3.7、3.9）。帽子をかぶせ、台本が脱がせ、ゴーストを読み直すと脱いだまま、起動し直すとかぶった姿になる（3.4、10.3）。姿を出していないスコープ 2 の記録が、読み直しの後にも戻る。合成でないシェルでは、控えに在って窓の無いスコープにも記録が戻る。合成シェルの窓の無いスコープでは、台本が脱がせた帽子が戻らない。初登場の役者が既定の姿で立った後に読み直すと既定のまま、起動し直すとかぶった姿になる（3.4）。
18. 同: SHIORI だけの読み直しで着せ替えが変わらず、その後の操作が新しい番人から書かれる（3.5）。
19. 入れ直し: `refresh,1` で使っているシェルを入れ直し、`\![reload,shell]` で既定の姿になる。`refresh` なしなら記録が残る（2.11）。seriko の側では、違う置き場の物を受け取らず、`saving` と今の姿を保つ。更新と、最上位のシェルの削除・入れ直しで記録が残る（2.9、2.10）。
20. `offline_dump` のテスト: シェルの記憶に記録を置いても、書き出す組が変わらず、ファイルも変わらない（7.1）。
21. `dress_initial_item_tests.rs`: 末尾で、直前が区切り線。選べる・選べないの 4 通り。`hidden` で出ない。選んで降ろし、起こすと既定の姿で、ファイルに鍵が無い（6.5〜6.7）。
22. 合成シェル（後から着地する側が足す）: 借りたサーフェスの着せ替えが合成シェルの記録に入り、相手のフォルダが変わらない。着ていなかった同じカテゴリのパーツは記録に入らない。読めない相手が在る間は名前を消さない（7.2、7.3）。
23. 役者（`actor-enter` の側が足す）: 登場・退場で記録が変わらず、最初の役者は戻した姿で立つ（7.4）。

### 実機の確かめ（Windows・実装の後）

- 着せ替えの在るゴーストで、選ぶ → 終了 → 起動、選んだ直後に強制終了 → 起動、シェルの切り替えの往復、3 種類の読み直し、最初の姿に戻す、を姿とログで見る。
- 書けないフォルダのエイリアスのシェルで、着せ替えても areka が終わらない。
- ぱすたを 10 分動かし、`dress_record_saved` が 1 件も出ない。

## Performance

書きは利用者の操作 1 回に 1 件で、番人のスレッドが行う。台本の `\![bind]` では、原因を見て戻るだけである。起動では UI のスレッドが、シェルの切り替えでは背景のスレッドが、記憶のファイルを 1 回多く開く。この時間は測っていないので、実機の確かめで起動の記録の時刻を見る。

## タスクの順

順と大きさは `tasks.md` に在る。

## 次の棚卸へ渡すこと

次の棚卸（`/kiro-next`）で、`popup-menu-shell-look` の brief へ次の文を足す。

> **2026-12-23 申し送り（`dressup-state-save` の設計より）**: 着せ替えの保存と「最初の姿に戻す」は `dressup-state-save` が作り、この spec の後に着地する。この spec の要件に次を入れる。
> 1. 項目を選んだら `areka_runtime` の `change_by_user`（`dressup-change-events` が作る）を、カテゴリ名とパーツ名で呼ぶ。`\![bind,…]` の合図を自分で組まない。組むと「利用者が変えた」と区別できず、保存されない。
> 2. `on` は、今の印を見て「着る」「脱ぐ」を決めて渡す。`mustselect` のカテゴリはいつも `Some(true)` で渡す。反対に替える形で渡すと、今着ている物を選び直した時に断られ、保存されない。
> 3. サブメニューの子の並びに区切り線を置けるようにする（手書きの並び `sakura.menuitem*` の `-` と同じ物）。`dressup-state-save` が、末尾に区切り線と「最初の姿に戻す」を足す。
> 4. 着せ替えの枠の子を組む所を 1 か所にし、右クリックしたキャラクターの分だけを出す。`menu,hidden` のときは枠を出さない。
> 5. 生きている決まり 6 から着せ替えのメニューを外さないと決まったら、`dressup-state-save` も始められない。

あわせて、`dressup-state-save` の版の置き場と台帳への登記を決める。
