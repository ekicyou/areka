# 設計の検証: nicxlive-rs

> 2026-12-23。`design.md`・`requirements.md`（「討議で決めたこと」を含む）・`research.md` と steering を読み、対話なしで検証した。
> 要件の討議で決まった事項（固定するコミット・スレッドと Renderer と Puppet の数・道具・置き場など）は前提として扱い、検討し直していない。
> 検証した場所は Linux のコンテナ（g++ 13.3・rustc 1.97）である。MSVC のビルドは動かしていない。

## 設計レビューの要約

設計は要件の 188 件を Traceability の表で全部受けており、境界（Owns・Out of Boundary・Revalidation Triggers）も要件の Boundary Context と合う。開発者の条件である「2 体を同時に扱える」は、設計者の試しのプログラムを回し直して再現した。MSVC でしか測れない値は、仮の答え・外れたときに直す所・止まる条件を分けて書いてあり、文書だけのウェーブの約束に合う。直す所は 3 つで、どれも設計の討議で決められる。安全な API の型の形に 1 つ穴が在り、CI の門がリポジトリの PR の手順とつながっておらず、Testing Strategy に 3 つの要件のテストが無い。

## 確かめたこと

設計の主張のうち、形を決めている物を自分で確かめた。上流は `/tmp/claude-0/s/142554166863/scratchpad/upstream/nicxlive`（`b406be4`）を読み、試しは設計者の `s2probe/probe_o2c`（`-O2 -DNDEBUG`）を回し直した。足した試しは同じ作業フォルダの `review/` に置いた。

| 設計の主張 | 確かめ方 | 結果 |
|---|---|---|
| 2 つの Renderer に 1 体ずつ読むと、1 体だけのときと同じ値になる | `probe_o2c long Aka Midori noterm` | 180 フレームで差 0 |
| 別のスレッドからの Tick は例外になる | `probe_o2c thread` | `bad_function_call` |
| フレームを交互に進めても、描き先と viewport を入れ直せば同じ | `probe_o2c interleave`（入れ直しなし・あり） | なしでは 2 つ目の Renderer が食い違い、ありでは 4 フレームとも同じ |
| 実行時を終えた後、別のスレッドで作り直せる | `probe_o2c rethread` | 30 フレームで差 0 |
| 1 つの Renderer に 2 体目を読むと、後の 1 体の命令だけが出る | `core/render/command_emitter.cpp` 75〜87 行 | フレームの開始が命令の列を空にしている |
| 上流はスレッドごとの変数を持つ | `thread_local` の検索 | `core/timing.cpp` 13〜16 行ほか 70 行 |
| ホストの呼び返しは、呼んだスレッドの shim の呼び出しの中でだけ起きる | スレッドを作るコードの検索・`njgGetRenderTargets` の本体 | 上流はスレッドを作らない。描き先の情報の読み出しは呼び返しを呼ばない |
| ビルドするソースは 69 本 | `CMakeLists.txt` と `cmake/*.cmake` の `.cpp` を数えた | `core`・`fmt`・`utils` で 69 本 |
| bindgen の出力は 4 つの的で同じ | `shimdraft/raw_*.rs` を `cmp` で比べた | 4 つとも同じ（488 行） |
| 要件の全部を Traceability の表が受けている | 要件の番号 188 件を表と突き合わせた | 欠け 0・余り 0 |

## Critical Issues（3 件・設計の討議へ送る）

### 🔴 Critical Issue 1: `&mut Puppet` を返す形では、安全なコードが 2 つの Renderer の Puppet を入れ替えられる

- **Concern**: `Renderer::load_*` と `puppet_mut` は `&mut Puppet` を返す。`Puppet` は総称の引数を持たない 1 つの型なので、利用者は `unsafe` を書かずに `std::mem::swap(a.puppet_mut().unwrap(), b.puppet_mut().unwrap())` と書ける（設計の型の形を写した見本 `review/swap.rs` が rustc 1.97 でコンパイルでき、入れ替わった）。入れ替えた後は、Renderer A の `tick` が B の Puppet を進めて A の状態だけが `Ticked` になり、A の `with_commands` は Tick していない A の命令を取り出す。A を手放すと B の Puppet が後始末される。設計は「Puppet を Renderer が持つので、利用者はこの順を破るコードを書けない」と書くが、この形では成り立たない。`host_mut` と `with_commands` の `&mut H` でも、同じ型のホストを入れ替えられる。
- **Impact**: 要件 6.7（後始末の順）・6.10（Renderer どうしを混ぜない）・8.2（順を外した呼び出しは nicxlive を呼ばずに断る）を、安全なコードで破れる。記憶の安全は shim のハンドルの表だけが守ることになる。下流の `puppet-*` の設計はこの API の形を前提に書かれるので、後で型を変えると Revalidation Triggers の 1 番目に当たる。
- **Suggestion**: Puppet の実体（ネイティブのハンドルと 2 つの表）を Renderer の非公開の欄に置き、利用者には借用の読み口を渡す。例: `puppet(&self) -> Option<PuppetRef<'_>>` と `puppet_mut(&mut self) -> Option<PuppetMut<'_>>`。読み口を入れ替えても、指す先は入れ替わらない。操作を `Renderer` のメソッドへ寄せる形でもよい。ホストの入れ替えは防がなくてよいので、「入れ替えると、解放が別のホストへ届く」とクレートの文書に書く。未決の事項 4 と合わせて決める。
- **Traceability**: 6.2, 6.7, 6.10, 8.2, 11.1
- **Evidence**: design.md「nicxlive」の公開の API の一覧・「Renderer」の Responsibilities・「実行時の持ち主」の 2 番目の項・「未決の事項と前提」4

### 🔴 Critical Issue 2: CI の 2 つの門が、リポジトリの PR の手順とつながっていない

- **Concern**: 設計は門を 2 つ PR の CI に置く。⑴ 実装の順の 2 が「PR の CI で 3 つの MSVC の的と Linux のビルドとリンクを通す（M1〜M7）」と書く。⑵ 完了のマージが全ジョブの緑を待つ（要件 15.9）。一方、`workflow.md` と `kiro-complete/SKILL.md` は、PR を完了のときに 1 回だけ作り、`gh pr create` の直後に `gh pr merge --squash` を呼ぶ。⑴ のために実装の途中で PR を開くと、完了のときの `gh pr create` は「既存 PR との衝突」で止まる（スキルの失敗の表に在る）。⑵ の待ちは今の手順に無い。設計は「`/kiro-complete` の PR の確かめに加える」と書くだけで、Modified Files に `kiro-complete/SKILL.md` も `workflow.md` も無い。マージの机を持ったまま 7 ジョブを待つ形になれば、並走するセッションのマージが止まる時間も延びる。この spec の後、2 クレートに触る PR で CI が赤でも、今の手順はそのままマージする。
- **Impact**: M1 と M2（外れると spec が止まるか shim の作りが変わる値）を測る手段と、要件 4.3・15.9 の門に、手順の裏づけが無い。実装のセッションが、その場で手順を作ることになる。
- **Suggestion**: 次の 4 つを設計に書く。(a) 途中の測定の道。ワークツリーのブランチを push し（`workflow.md` は CI のための push を認めている）、下書きの PR を 1 つ開いて回す。x64 と i686 は Windows の机で測れるので、CI でしか測れない物（ARM64・Linux・`windows-2025-vs2026` の道具）を分けて書く。(b) 完了の道。下書きの PR を使い回して緑を待つ手順を、この spec の 1 回だけの手順としてタスクに書くか、`kiro-complete` を「PR が既に在れば使い回す・PR の CI が在れば緑を待つ」に直して Modified Files に足すか、どちらかを選ぶ。(c) CI を待つ間のマージの机の扱い。(d) この spec の後の PR で CI が赤のときの扱い（`tech.md` に書く文）。
- **Traceability**: 4.3, 15.6, 15.9, 15.12
- **Evidence**: design.md「実装の順」2・「TargetCi」の Implementation Notes・「Modified Files」。`.kiro/steering/workflow.md` の「Step 8. リモート同期」。`.claude/skills/kiro-complete/SKILL.md` 565〜569 行と 678 行

### 🟡 Critical Issue 3: Testing Strategy に要件 9・10・12 のテストが無く、ログのテストは既存の見張りと要件 1.2 の両方に当たる

- **Concern**: Testing Strategy のテストは、要件 10（パーツの番号と表の 7 件）・要件 12（誤りの型とログの 7 件）・要件 9 の中身（9.1・9.2・9.4〜9.9）を 1 つも挙げていない。`model_count_test` が見るのは命令の種類ごとの数だけである。さらに、ログのテスト（12.4〜12.7）には `tracing` の受け手を差す呼び出しが要る。ワークスペースの見張り `with_default_guard_test` は、`log-capture-kit` の外でこの呼び出しを見つけると、例外の表（今 14 件）に無い限り赤にする。要件 1.2 は kit への依存をテスト用でも禁じるので、共有の捕捉は使えない。`research.md` 1.4 が挙げた見張りは 4 つで、この見張りは入っていない。
- **Impact**: タスク分解は Testing Strategy からテストを起こすので、3 つの要件のテストがタスクに入らない。ログのテストは、実装の段で全体テストが赤になってから気づき、境界の外のファイル（見張りの例外の表と件数）を直すかどうかを、その場で決めることになる。
- **Suggestion**: Testing Strategy に 3 つ足す。パーツのテスト（DrawPart と、相手がパーツの ApplyMask の番号が表に在る・同じ名前のパーツが別の番号で載る・読み直しで同じ番号になる）。命令の中身のテスト（ApplyMask の相手と dodge・DynamicPass の欄・`render_targets`・0 のハンドルが `None`）。誤りとログのテスト（誤りの種類ごとに 1 件・ログが出所 `nicxlive::native` で届く・UTF-8 でないバイトが置き換え文字になる）。ログの受け手の差し方は、見張りの例外の表に 1 件足す（Modified Files と Boundary に書く）か、中継の関数だけを受け手なしで確かめるかを決めて書く。
- **Traceability**: 1.2, 9.1, 9.2, 9.4, 9.5, 9.9, 10.1〜10.6, 12.2, 12.4〜12.7
- **Evidence**: design.md「Testing Strategy」・「Existing Architecture Analysis」の 3 番目の項。research.md 1.4。`crates/log-capture-kit/tests/with_default_guard_test.rs` の `ALLOWED_DIRECT_CALLS`

## 設計の良い点

- **上流の動きを実行で裏づけてから形を決めている。** スレッドに縛る・1 つの Renderer に 1 体・Tick と取り出しの前に描き先と viewport を入れ直す・実行時の初期化で時計を入れ直す、の 4 つは、どれも試しの結果から決めてあり、回し直して同じ結果になった。開発者が spec の取り下げの条件にした「2 体の同時の表示」に、測った根拠が在る。
- **測れない値の扱いが、止まる条件まで書いてある。** M1〜M10 は仮の答えと直す所を持ち、spec を止める値（M1・M2）とほかの値を分けている。構造体を幅の決まった型だけで作る決定は、束縛を 4 つの的で 1 つにし、配置の食い違いを `static_assert`・束縛の定数の式・`layout_test`・ヘッダーの指紋の 4 か所で見つける形につながっている。

## 最終の判定

**GO**（3 件を設計の討議で決めてから、タスク分解へ進む）

- **理由**: 既存の構成との食い違いは無く、要件は全部受けてあり、実装の順も決まっている。3 件は API の 1 つの型の形・手順の書き足し・テストの書き足しで、骨組みは変わらない。MSVC で測っていない値は、文書だけのウェーブの約束どおりに扱ってある。
- **次にすること**:
  1. 設計の討議で、Critical Issue 1〜3 と、設計の「未決の事項と前提」14 件を決める。Issue 1 は未決の事項 4 と、Issue 2 は未決の事項 11 と一緒に扱う。
  2. `design.md` を直した後、`/kiro-spec-tasks nicxlive-rs` でタスクを作る。MSVC の測定（M1〜M10）と上流の最新の確かめを先頭に置く。
  3. 実装を始めるセッションは、先に `/kiro-validate-design nicxlive-rs` で今のコードとのずれを確かめる（`docs-only.md` の決まり）。

## 細かい気づき（討議に上げるかは任意）

- **`NDEBUG` の理由が片側だけである。** 設計は C の `assert`（31 か所）がプロセスを落とすことを理由に挙げる。上流には `#ifndef NDEBUG` の塊が 80 在り、多くは添え字と長さの検査で `AssertError` を投げる。`NDEBUG` が無ければ、shim がこれを受けて `Error::Exception` にできる。`NDEBUG` が在ると検査は消え、`#ifdef NDEBUG` の 4 か所のうち 3 か所（`core/math/veca.hpp` 47 行・`core/compat/assert_error.hpp` 35 行と 48 行）は `std::abort()` になる。意味だけを壊した Aka を 12 種作り（範囲の外のインデックス・足りない UV・範囲の外のテクスチャの番号など）、`NDEBUG` つきのビルドで読ませたところ、落ちた物は無かった（5 種は失敗を返し、7 種は読めた）。未決の事項 6 の討議に、この両面を足すとよい。
- **範囲の外のインデックスは、そのまま命令に出る。** 上の試しで、インデックスに 60000 を入れたモデルが読めた。`DrawPart::positions` などは、位置と数が共有バッファの長さに収まるかを窓を開く時点で確かめる、と設計に書く。「公開の関数は panic しない」の約束を保つためである。
- **スレッドの終わりでの後始末。** Renderer を `thread_local!` に置くと、上流のスレッドごとの変数が壊された後で Drop が走りうる。Linux で同じ順を C++ で作り（`review/tlsorder.cpp`・Arch-chan・1 フレーム）、valgrind で見たが、不正な読み書きは出なかった。クレートの文書の「スレッドの決まり」に、Renderer をスレッドの終わりより前に手放すと書けば足りる。
- **モデルの置き場の引き方。** テストは `CARGO_TARGET_TMPDIR` の親を読み、取り寄せの道具はリポジトリの `target/` へ書く。cargo の出力の置き場を変えた机では、2 つが食い違う見込みである（コードの読みだけで、実行では確かめていない）。
- **Aka と Midori の取り寄せ先は Git LFS の配信である。** 新しいワークツリーごと、CI の 5 つのジョブごとに 38 MB を取る。相手の転送量の枠を使うので、CI では取り寄せた物を `actions/cache` で持つ案を検討するとよい（枠の大きさは確かめていない）。
- **`OwnedFrame` が `Send` であることを、公開の約束に書く。** 実行時が 1 つのスレッドに縛られるので、描くスレッドが別の下流は、写しを送るほかに道が無い。
- **`pub use raw::*` は、`bindings_visibility_guard_test` を名前で避けている。** `-sys` クレートは束縛を公開するのが役目なので筋は通る。見張りの意図（生成した束縛を公開しない）との関係を、未決の事項に 1 行足して開発者に見せるとよい。
- **書き方の食い違い。** VendorTree の本文は環境変数を `NICXLIVE_COMMIT`・`BOOST_VERSION` と書き、RawBindings のコードは `NICXLIVE_SYS_COMMIT`・`NICXLIVE_SYS_BOOST_VERSION` を読む。Components の表の Req Coverage に、1.1〜1.3・1.5〜1.8・14.1〜14.6・14.16〜14.18 が無い（Traceability の表には在る）。
