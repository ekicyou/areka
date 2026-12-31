# Brief: play-package

> 決まりの正本: `doc/ideas/play-layer-folders-2026-11-28.md`（1 章・2.1〜2.3・2.6・2.8）。

## Problem

- **劇の作者**: ノベルゲーム（劇）を、ゴーストと同じ形の入れ物として配り、areka で遊ばせたい。いまの areka には、劇を入れる種別も、劇の置き場も、劇を始める入口も無い。
- **遊ぶ人**: デスクトップのゴーストを動かしたまま、劇を専用の窓で遊びたい。

## Current State

- 書庫の種別は `ghost`・`shell`・`supplement`・`balloon` の 4 つだけを受け、ほかは断る（`crates/areka-nar/src/manifest.rs` の `parse_kind`）。
- 根の最上位は `ghost/`・`balloon/`。根は並びで何本でも登録できる（完了 `areka-P0-baseware-root-list`）。
- 1 つのプロセスで動くゴーストは 1 体（`multi-ghost-runtime` が何体も動かす土台を作る）。
- 起動の入口は、起動の引数・右クリックのメニューの「ゴースト」・台本の切り替えのタグ。

## Desired Outcome

- play 層は ghost 層の上位で、ukadoc に無い areka の拡張である。劇は、設計の上でゴーストと同じ入れ物で、違いは「既定がウィンドウモード」と「配下にゴーストを持てる」の 2 つだけである。
- `type,play` の書庫は `play/<directory>/` に入る。SSP には断られてよい。
- 劇の中は `master/`・`ghost/`・`shell/`・`balloon/`。master は `master-folder-resolve` の関数で解く。
- 配下の `ghost/` は、そのゴーストのシェルとバルーンを劇と一緒に配る置き場で、配下のゴーストの SHIORI は起こさない。台詞は全部、劇の SHIORI が書く。主の流れに入る台本は送り手を持つ形のまま扱い、「劇の SHIORI 1 つだけ」と決め打ちしない（配下の SHIORI を後から足せるように）。
- 劇は専用の窓で始まり、デスクトップのゴーストと並んで動く。劇を始めても、デスクトップのゴーストは降ろさない。
- 別の劇なら同時に何本でも開ける。同じ劇は 1 つだけで、2 つ目を開こうとしたら、開いている窓を前に出す。
- 劇の窓を閉じたら、劇の SHIORI へ正典の `OnClose`（Reference0＝`user`）を送り、終わりの台本を流してから降ろす。右クリックのメニューの「終了」と同じ道。
- 劇も「1 体」に数える。最後の 1 体（ゴーストでも劇でも）が止まったとき・「すべて終了」・OS のシャットダウンで、`OnCloseAll` → `OnClose` で全員を止め、アプリも終わる。
- 劇を始める入口は 3 つ: 右クリックのメニューの「劇」の一覧・`type,play` の書庫を入れ終えた直後・起動の引数（劇の根を渡す）。
- 劇の記憶は `play/<名>/master/profile/areka/`。

## Approach

ゴーストの入れ物と同じ部品を使い、劇だけの違い（種別・置き場・配下・既定の窓・入口）を足す。何体も動かす土台は `multi-ghost-runtime`、窓と窓の中の演出は `shell-multi-compose`（ghost 層の働き）に任せる。

## Scope

- **In**: `type,play` のインストール・`play/` の目録・劇の master と配下の `ghost/` の読み・既定がウィンドウモードで始まること・同じ劇を 1 つに限ること・窓を閉じたときの終わり方・劇を「1 体」に数えること・入口 3 つ・決定論テスト。
- **Out**: ゴーストの台本から劇を開く入口（`play-open-directive`）・全画面の許可（`fullscreen-consent`）・窓の中の演出とウィンドウモードの出入り（`shell-multi-compose`）・素材の探し方と識別子（`ghost-material-metadata`）・命令の名前と形（pasta の `novel-areka-contract`）・配下のゴーストの SHIORI を起こすこと。

## Boundary Candidates

- 劇の書庫と置き場（インストール・目録）。
- 劇の起動と終わり（入口・同じ劇は 1 つ・窓を閉じたとき・アプリの終わり方への参加）。

## Out of Boundary

- 何体も動かす土台そのもの（`multi-ghost-runtime`）。
- 劇の中の素材を借りる決まり（`ghost-material-metadata`）。

## Upstream / Downstream

- **Upstream**: `master-folder-resolve`・`multi-ghost-runtime`・`ghost-material-metadata`・`shell-multi-compose`（ウィンドウモード）。
- **Downstream**: `play-open-directive`・`fullscreen-consent`（劇の設定の置き場）・`areka-usage-stats`（演劇の信号）・pasta の劇。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `install-package-type`（`type,package`・書庫の種別を読む所が同じ）・`multi-ghost-runtime`・`ghost-call`。

## Constraints

- 既定の動作を変えない（ゴーストの起動・切り替え・終了は今と同じ）。
- メッセージボックスは使わない。
- 区分 A・ノベルゲーム基盤の段。

> **pasta の取り決めとのすり合わせの決め**（正本は `doc/ideas/play-layer-folders-2026-11-28.md` の 2.10）: areka 向けの劇は `type,play` の `.nar`、SSP でも動かす台本は `type,ghost` の `.nar` で配る。`type,ghost` で配ったものも、areka では命令でウィンドウモードに入れば同じ演出が使える。利用者の設定（窓の形・全画面の許可・役者の差し替え）は areka が持ち、演劇の状態（保存データ）は劇の SHIORI が持つ。

> **pasta の取り決め（取り決めの版 1）からの依頼 05「舞台」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/05-stage.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半）:
> - 劇は起動したら始めからウィンドウモードで開く。開いた時点で 1920×1080 の比で黒く描き、最初の 1 本の頭の入る命令（`\![play,stage,1,幅,高さ]`）で仮想座標系を決める（窓は開き直さない）。
> - 劇の中で `\![play,stage,0]` が届いたら、効かせずに記録する。劇を終える意味に読まない。
> - 配布の形（`type,play` と `type,ghost`）と、areka の側に保存の控えを作らないことは、上の「すり合わせの決め」のとおり。文字の速さは `sakura-time-directives`、`\![play,open,識別子]` は `play-open-directive` の持ち物。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。

> **2026-12-14 申し送り**: 劇の入れ物に `surfaces.txt` は置かない。劇がサーフェスを組み合わせたり改変したりするときは、劇の `shell/` に持つマスターシェルを合成シェル（`composite-shell`）にして、その `surfaces.txt` に書く。改変しない役者は、今の決めどおり `\![play,cast,set,…]` で相手のシェルを直に借りる。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **前提の変化（書庫の種別）**: 今の種別は `ghost`・`shell`・`freeshell`・`supplement`・`balloon` の 5 つ（`crates/areka-nar/src/manifest.rs:255` の `parse_kind`）。`type,play` は、新しい種別を足した `freeshell-install` の先例に従う。
- **前提の変化（根）**: 根の最上位は `ghost/`・`balloon/`・`shell/` の 3 つ（`crates/areka-ghost/src/catalog_roots.rs:122` の `StoreKind`）。`play/` は 4 つ目になる。
- **前提の変化（何体も動かす土台）**: `multi-ghost-runtime` と `multi-ghost-closing` は着地済みで、Current State の「動くゴーストは 1 体」は古い。起動の入口に、右クリックのメニューの「他のゴーストを呼ぶ」が増えた。
- **前提の変化（並びの命令）**: 2026-12-14 の申し送りの `\![play,cast,set,…]` は、2026-12-15 の開発者の裁定で `\![actor,enter,…]` に替わる（舞台の分は `shell-multi-compose`）。
- **先に要るもの**: `master-folder-resolve`（master を解く関数）・`ghost-material-metadata`（識別子から置き場を引く表）・`shell-multi-compose`（ウィンドウモードの窓と出入り）。3 本の設計が済むまで、この spec の設計は書けない。
- **規模**: 16〜22 タスク（見立て。要件の段で測り直す）。
- **優先度の区分**: A。**要件定義のモデル**: Opus（種別・目録・閉じ方・何体もの数え方は、どれも着地した先例に従う）。

## 申し送り（`master-folder-resolve` より・2026-12-24）

- 劇の配下のゴーストのフォルダを `master` という名前にすると、起動のたびに `master_both_places` の警告が出る。使う master は正しい。劇でこの警告を止めるかは、この spec が決める。
- 劇に `type` が `ghost` でない別の種別を認めるかも、この spec が決める。認めるなら、`ghost_home.rs` の判定を変える。
- 出どころ: `master-folder-resolve/design.md`「討議で決めたことと残る危険」と「Non-Goals」。

## 申し送り（`install-package-type` より・2027-01-01）

- **変わった事実**: `type,package` の書庫を入れられるようになった。中身は 1 つずつ、単体の書庫と同じ `run_content`（`crates/areka/src/install/content.rs`）を通る。`parse_kind` に `play` を足すと、パッケージの中の劇も受けるようになる。
- **見直しが要る論点**: パッケージの中の劇を受けるか。受けるなら、入れ終えた直後に劇を始める決まりを、中身が何本もあるときにどう読むか。
- **参照先**: `completed/install-package-type/design.md` の「Revalidation Triggers」。
