# 設計の検証: balloon-canon-residue

2026-12-23 に、作業ブランチのコミット `be967b3` のコードを読んで検証した。Linux のクラウドで読んだだけで、ビルド・テスト・実機・SSP は動かしていない。行番号はこの時点のもの。クレート名の先頭の `areka-` は省く。

## 要約

判定は **GO（条件付き）**。「配置が側を持ち、同じ関数で 2 か所が面を選ぶ」という骨組みは今のコードに合い、要件も全部拾っている。ただし、このまま実装すると、絵とプロパティが食い違ったまま戻らない場面、バルーンの位置がずれたまま残る場面、最初に反対の向きの絵が見える場面がある。どれも設計の文を直せば済むので、タスクに分ける前に反映する。

## 重大な問題（3 件）

### 🔴 1. seriko とプロパティの表が、食い違ったまま戻らない場面が 2 つある

- **問題**:
  - (a) 台本がまだ面を頼んでいないスコープで `\b[99]`（組が 2 枚とも無い番号）が断られると、今の `refuse_missing_balloon` は控えを `selected: 0` で作る（`seriko/src/state_balloon_face.rs` の `refuse_missing_balloon`）。設計は「今と同じに断る」と書く。一方、表の「前の面」は実際に出している面である（`runtime/src/balloon_props.rs` の `install` の `previous`）。
  - (b) バルーンの切り替えで `commit` から `finish_balloon` までの間に側が変わると、材料を配る相は古いバルーンの語で組んだ材料を seriko へ送る。新しいバルーンの面を選び終えた seriko が、古い語を持つ。`finish_balloon` は表だけを直すと書かれており、側が `sent` と同じなら送り直さない。台本の向きが効いている間は語が空なので起きない。起きるのは `balloon.alignment` が `none` のときなどに限られる。
- **影響**: (a) の例: 既定の面が 2、左に出すスコープで `\b[99]` の後に側が右へ変わると、seriko は 0 の組から面 1 を、表は 2 の組から面 3 を選ぶ。次に `\b[ID]` が成功するまで絵と `num` が違う。要件の用語も「出している面の番号を代わりに使う」と書いており、seriko の側が誤りになる。
- **直し方**: (a) 断るときに新しく作る控えの `selected` を、その時点の `chosen_balloon_face` の答えにする。(b) `finish_balloon` で語の表を作り直したら、そのスコープを `dirty` にし、同じ巡の相に seriko へも送り直させる。`balloon_face_agreement_tests.rs` に、既定の面が 2 のまま `\b[99]` → 側の変化の列と、切り替えの途中の側の変化の列を足す。
- **要件**: 用語「頼んだ面」、3.1、4.2、4.3、6.4
- **設計の場所**: 「SerikoFacePolicy」の `\b[ID]` の項、「FacePolicyPhase」、「バルーンの切り替え」

### 🔴 2. 作者の DPI が違うバルーンへ切り替えると、位置の直しを誤る

- **問題**: `settle_balloon_extent` は、前後の大きさをどちらも「原寸 × 今の倍率」で求める。倍率は「窓の DPI ÷ 作者の DPI」で（`emo-present/src/scale.rs` 9 行）、バルーンを切り替えると作者の DPI も替わる（`emo-present/src/presenter/replace.rs` 118 行）。前の原寸に新しい倍率を掛けた値は、前の窓の大きさではない。`finish_balloon` の据え直しは前の窓の大きさで解くので（`SizeSource::Window`・大きさの照合は後の相）、この誤りは打ち消されない。
- **影響**: 画面が 96 DPI で左に出す例。
  - 幅 300（作者 96）から幅 600（作者 192）へ替えると、窓の幅はどちらも 300 px なので動かないのが正しい。設計の式では 600 → 300 px、300 → 150 px と数え、150 px 左へずれる。
  - 幅 300（作者 96）から幅 300（作者 192）へ替えると、窓は 150 px に縮む。原寸が同じなので何もせず、キャラクターとの間が 150 px 空く。
- **直し方**: `LandedBalloonExtent` に、その原寸を描いたときの作者の DPI も持たせる。前の大きさは前の作者の DPI で、新しい大きさは今の作者の DPI で求め、窓の DPI・表示倍率・タグの倍率は両方に今の値を使う。「変わっていない」の比べも、原寸と作者の DPI の両方で行う。画面の DPI や表示倍率だけが変わったときに二重に足さない性質は保てる。`balloon_extent_tests.rs` に上の 2 例を足す。
- **要件**: 6.2、1.6
- **設計の場所**: 「BalloonExtent」の「前後の大きさは、どちらも原寸を今の倍率で直した値にする」

### 🔴 3. 台本の頭の `\![set,balloonalign]` で、反対の向きの絵が最初に見える

- **問題**: 1 巡の中で、可視性の相がバルーンを見せた後に、位置の指令の相が側を変える（`runtime/src/frame.rs` の `run_seat_phases`）。設計では絵が替わるのは次の巡以後なので、`\![set,balloonalign,right]\0\s[0]…` で文字が同じ巡に出ると、右に置いた左向きの絵が 1〜2 巡見える。設計はこれを「側の変化（3.2）」とみなして Open Questions の 2 に残している。
- **影響**: 要件 1.5 の「反対の向きの面を一度も見せない」を満たさない。起動の台本の頭で向きを決めるのは普通の書き方なので、毎回の起動で起きうる。台詞の途中の変化でも、位置と絵が 1〜2 巡食い違う。
- **直し方**: 設計が控えに置いた案 C を最初から入れる。材料を配る相は、表の `set_policy` が返した面を同じ巡に表示層へ出し、`after_drain` と同じ書き手 → 大きさの照合 → `settle_balloon_extent` を続けて通す。相は描画より前なので、その巡に描く絵は新しい側になる。seriko の選び直しは今の設計のまま残し、後から届く同じ面の指令は面を変えない。seriko が前の材料で出した指令が後から届いて 1 巡戻る場合だけが残る。案 C を採らないなら、要件 1.5 に例外を書いて開発者の承認を得る。
- **要件**: 1.5、3.2
- **設計の場所**: 「側が変わったとき」の図、設計の決定 2・14、「Open Questions」の 1・2

## 良い点

1. **側を変える道の洗い出しに漏れが無い**。`install_balloon` を呼ぶ所（`placement` の `reseed.rs`・`face_windowposition.rs`・`script_balloon.rs`・`reset_balloon_pos.rs`・`reseed_scaling.rs`）を数え直し、「側を書く所」の表と合った。側を引数にするので、書き忘れはコンパイルで止まる。
2. **堂々巡りを作りで防いでいる**。側の語を組の偶数の面だけから取るので、選んだ面が側を変えない。`\b[ID]` と材料がどちらの順で届いても、問題 1 を除けば 2 か所の答えは同じになる。

## 確かめた主張

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

| 見たこと | 結果 |
|---|---|
| クレートの依存の向き | 正しい。7 つの `Cargo.toml` で、`seriko` は `placement`・`emo-present` を使わず、選びを置く `parsers` は全部から見える |
| 起動の順 | 成り立つ。`wire_runtime` は実行系を起こす前に表の先入れと面の集まりの送信を済ませており、その前に材料を足せる |
| 線の順 | seriko の出口は、トークの列と普通の列をまたいで送った順に届く（`actor/src/retained.rs` 9 行）。`\b` の指令と選び直しの指令は入れ替わらない |
| 隠れているときに `ShowBalloon` だけを出す | 成り立つ。バルーンの可視性は `External` で、`ShowSurface` は窓を見せない |
| 大きさの差の式 | 作者の DPI が同じなら 4 つの側で正しい。左は横だけ、右は 0、頭上は横の半分と縦、足元は横の半分を直す |
| 台本の値がある・利用者が動かした | 今の `reanchor_after_balloon_resize` と `BalloonUserMoved` に任せており、二重に直さない |
| 起動の標準の位置 | 面 0 で測り、装着の巡の大きさの照合で直す。文字が後の巡に出れば最初から正しい。同じ巡に出るときは設計どおり実機で測る |

## `seriko-missing-surface-default` との重なり

決めの食い違いは無い。あちらはシェルの `\s`、こちらはバルーンの `\b` の腕を直す。ただし、設計の「Revalidation Triggers」に書いた共有ファイルは正しくない。

- 両方が直すのは、`seriko` の `actor.rs`・`actor_shell_arm.rs`・`lib.rs`、`runtime/src/frame/switch.rs`、`doc/compat-architecture.md`、`doc/ukadoc-coverage/ledger/assets.toml`。
- `resolve.rs` は、この設計では直さない。
- どちらも main にあるのは文書だけなので、実装が後に入る方が行番号と `switch.rs`（937 行・上限 1,000 行）の行数を取り直す。

## 小さな指摘

1. **直すテストの表の漏れ**。`windowposition` の組を直に渡す次の所も、`.into()` が要る見込み。コンパイルで見つかる。
   - `placement/src/reseed_tests.rs:515`
   - `placement/src/script_balloon_overlay_tests.rs:43`・`:134` の前後
   - `placement/src/balloon_offset_supply_tests.rs:146`
   - `placement/src/script_balloon_lifetime_tests.rs:342`
   - `placement/src/scope_add_tests.rs:130`（`AddedScope` の欄の型も替えるとき）
2. **期待値が変わるテストの漏れ**。`runtime/src/frame/display_scaling_reseed_tests.rs` の `the_side_not_swapped_returns_to_its_material_from_before_the_swap` は、バルーンの欄に採寸の値を期待する。設計は出している面の原寸へ替えるので、値が変わる。こちらはコンパイルでは見つからない。
3. **表示倍率の解き直しとの重なり**。`reseed_for_scaling` は `StandardSizes` の大きさで据える（`placement/src/reseed_scaling.rs:112`）。整合待ちの間に面が替わり、反映し終えた原寸だけが古いと、後の `settle_balloon_extent` が差をもう 1 度足す。材料の大きさで据えたときは、反映し終えた原寸もその値へ進める、と書いておく。
4. **往復で元に戻る条件**。頭上・足元は半分の割り算を使うので、面 0 → 2 → 0 の間にキャラクターの幅が変わると 1 px ずれうる。「キャラクターの大きさが同じなら」と条件を書く。
5. **足す量の符号**。「左なら幅の差」は、式どおりなら「−（新しい幅 − 前の幅）」である。文にも符号を書く。頭上の幅と高さ、足元の幅も同じ。

## 最終判定

- **判定**: GO（条件付き）
- **理由**: 骨組み・依存の向き・スレッドの間の順は今のコードに合う。3 件の問題はどれも、部品の決まりを足すか控えの案を採れば直り、設計を作り直す必要が無い。
- **次の手順**:
  1. 設計の話し合いで 3 件の直し方を決める。3 は、案 C を採るか、要件 1.5 に例外を書くかの選択になる（推奨は案 C）。
  2. `design.md` に 3 件と小さな指摘を反映する。
  3. `/kiro-spec-tasks balloon-canon-residue` でタスクに分ける。
