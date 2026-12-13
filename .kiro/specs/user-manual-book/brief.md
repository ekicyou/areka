# Brief: user-manual-book

> 起票: 2026-12-13（`/kiro-discovery`）。区分 A。版の列は v0.4.5。v0.4.0 を遅らせない割り込みとして先に取る。**着手 2026-12-24 から・公開日 2026-12-25**。
>
> 印の意味: **【決まり】**＝開発者が決めた。**【推す】**＝案で、要件の討議で決める。

## Problem
- **利用者**: areka の入れ方と使い方を知りたい人。説明は配布の zip の中の `README.txt` 1 枚に集まっていて、入れる前には読みにくい。知りたいことを探す手がかりは「■」の見出しだけで、絵も検索も無い。
- **ゴーストの作者**: 作者向けの説明（エイリアス・ゴーストの中のバルーン・WebP のバルーン）が、利用者向けの説明の間に挟まっている。

## Current State（main `595c47e8`）
- `dist/README.txt` は 570 行・約 82KB。見出しは 18。起動オプションだけで 139 行あり、「■ 入手のしかた」は 399 行目。直近 1 か月で 14 回変わっている。
- リポジトリの `README.md` の「いまできること」は 2026-10-02 時点のままで、「複数体の同時表示はまだありません」が `dist/README.txt` の説明と食い違う。
- winget の案内文は `dist/winget/` の 2 ロケールの `InstallationNotes`。
- 公開の頁は無い（GitHub Pages は無効・mdBook の設定も無い）。`.github/workflows/` は `release.yml`（`v*` のタグで起きる）と `crates-io.yml` の 2 本。
- `dist/README.txt` に頼っている所:
  - `areka.exe --help` が exe の隣の `README.txt` を開く（`crates/areka/src/cli/help.rs`）。
  - 記憶を書けないときの知らせが「説明書（README.txt）の「■ 記憶の置き場」」を案内する（`crates/areka-session/src/alert.rs` の `MEMORY_WRITE_FIX`・`alert_memory_write_tests.rs`）。
  - 内部用の起動オプションが載っていないことを確かめるテスト（`crates/areka/src/cli/parse_extra_ghost_tests.rs`）。
  - 梱包と中身の判定（`tools/package.ps1`・`tools/package.selftest.ps1`）。
  - `/release` が「時点」の行の日付だけを直し、足した行 1・消した行 1 であることを確かめる（`.claude/skills/release/procedure.md` の 2.2）。
- 同じ開発者の pasta は、mdBook のマニュアルを GitHub Pages で公開している（https://ekicyou.github.io/pasta/ ・`book/` と `.github/workflows/manual.yml`・mdBook 0.5.4・MIT）。日本語の検索の索引を 2 文字ずつに作り直す道具（`book/tools/bigram-index/`）と、リンクと見出しの検査（`book/tools/link-check.mjs`）がある。

### winget の入れ方で説明が足りない所（winget 1.30.320 のソースと開発機の記録で確かめた）
- 管理者の端末から `--scope` なしで入れる・上げると、`0x8a15007d`（利用者ごとに入れた物は管理者の端末から扱えない）で止まる。普通の端末から打てば通る。外すときも同じ判定がある（外すときの実機の確かめはしていない）。
- 管理者の端末で `winget install Areka.Areka.Portable --scope machine` と打つと、全員向け（`C:\Program Files\WinGet\Packages\` の下）に入る。ゴーストと記憶は利用者ごとの置き場に残る（完了 `areka-P0-user-data-root` の実機の確かめ）。
- portable では、マニフェストの `Scope` は使われない＝配る側で既定を全員向けにはできない。利用者の winget の設定（`installBehavior.preferences.scope`）では変えられる。
- 上げ直しのときに出る「Review PATH for …」は、`ArchiveBinariesDependOnPath: true` の形で入れた物を上げ直すと毎回出る。入っている間はその PATH の項目を消してはいけない。外した後に残った項目は消してよい。
- **確かめていない**: 利用者ごとから全員向けへの入れ替えの通し・全員向けのままの上げ直し（管理者の端末の `winget upgrade --all` を含む）。頁に書く前に測る。

## Desired Outcome
- `https://ekicyou.github.io/areka/` で、入れ方・使い方・困ったときの対処を、章から選んでも検索しても読める。areka を入れる前の人も読める。
- 詳しい説明の正本は 1 か所（ブック）だけになり、同じ説明を 2 か所で直さなくてよい。
- 配布の zip の `README.txt` は、ネットにつながらなくても起動・終了・困ったときの最初の手当て・ライセンスが分かる短い文になり、ブックの URL を載せる。
- 公開中の版を使う人が、まだ出ていない機能の説明に迷わない。
- main に入った直しは、リリースを待たずに頁へ出る。リンク切れがあるときは公開されない。

## Approach
**ブックを正本にして `dist/README.txt` を短くする【決まり】**。リポジトリの `book/` に mdBook の原稿を置き、GitHub Actions で検査して GitHub Pages へ公開する。pasta で動いている形を写し、持ち込むのは mdBook・日本語の検索・リンクの検査だけにする。

採らなかった案:
- **`README.txt` をそのままにしてブックを足す**: 同じ説明が 2 か所に残り、食い違う。
- **`README.txt` からブックを自動で作る**: 正本は 1 つになるが、章の並びの読みにくさが残り、絵も入れにくい。
- **リリースのときだけ公開する**: 版とのずれは出ないが、説明の誤りを直しても次のリリースまで届かない。

## Scope
- **In**:
  - `book/`（mdBook の設定・目次・原稿）と、検査と公開のワークフロー 1 本。公開は main だけ。PR では検査までを行う。
  - 章立て【推す】: はじめに／入れ方（zip・winget・管理者の端末・上げ直し・外し方・Windows App Runtime）／使い方（起動と終了・メニュー・ゴーストとバルーンの入れ方・複数のゴースト・更新・置き場・記憶）／困ったとき（既知の制限・動く絵の上限を含む）／Claude Desktop とつなぐ（MCP のポートを含む）／起動オプション／ゴーストとバルーンの作者の方へ。
  - 案内役（メインナビゲーター）は「ぱすたさん」【決まり】。細かい決めごとは下の「案内役」の節。
  - `dist/README.txt` の説明の引っ越しと、残す文の書き直し。同梱のバルーンとライセンスの節は zip に要るので残す。
  - 上の「頼っている所」のうち、節の名前や中身が変わって合わなくなるものの直し。
  - 未公開の機能の印（例「0.4.5 から」）の付け方と、リリースのときの扱い。
  - 入れ方の章に、上の「winget の入れ方で説明が足りない所」を入れる。winget の `InstallationNotes`（2 ロケール）は要点とブックの URL にする。
  - `README.md` の「いまできること」「入手と起動」を今に合わせ、詳しい説明はブックへ送る。
  - これからの spec が利用者向けの説明をどこへ書くかの決まり（`structure.md` と、`dist/README.txt` を名指しするスキル）。未着手の brief の「`dist/README.txt` に書く」の読み替え。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- ブックの器（mdBook の設定・検索・リンクの検査・公開のワークフロー）。
- 原稿（引っ越しと章立て）。
- 配布物の説明書と、それに頼っているコード・道具・手順。

## Out of Boundary
- キーフレームの文法の頁（正本は `doc/keyframe-grammar.md`）・ukadoc との互換の表・内部設計・英語版。章として後から足せる。
- pasta のマニュアルの着せ替え・台詞の部品・旧版の保存・印刷用の頁の手当て。
- ブックを zip に同梱すること、areka の中でブックを表示すること（説明書の窓は `readme-viewer`）。
- インストーラー版（名乗り `Areka.Areka`・予約のまま）。
- `doc/` の開発者向けの文書の引っ越し。

## Upstream / Downstream
- **Upstream**: なし。
- **Downstream**: 利用者に見える動きを変えるすべての spec（説明をブックの章へ書く）。キーフレームの 8 本（作者向けの章を足せる）。`/release`（説明書の「時点」の行・未公開の機能の印）。

## Existing Spec Touchpoints
- **Extends**: なし。
- **Adjacent**: `dist/README.txt` を触る予定の未着手の brief＝`double-boot-guard`・`elevated-drop-filter`・`install-live-target-hazards`・`log-file-retention`・`readme-viewer`・`release-code-signing`・`resident-ghost-rotation`・`start-menu-entry`・`update-check-options`・`version-info-menu`。`start-menu-entry` は winget の案内文と `README.md` の起動の文も触る。

## Constraints
- **v0.4.0 を遅らせない【決まり】**。ほかの spec の着地やリリースの条件にしない。
- **着手は 2026-12-24、公開日は 2026-12-25【決まり】**（ぱすたさんの告知と同じ日）。それより前に頁を出さない。1 日で仕上げるので、表情の切り出しは、着手の前に「ぱすた開発」へ頼んでおく。
- 1 日に収まらないときは、「入れ方」「使い方」「困ったとき」の章と公開を先に仕上げる。`dist/README.txt` は、行き先の章がそろうまで短くしない。
- v0.4.0 の公開は年末の見込みなので、頁は v0.4.0 より先に出る見込み。公開日の時点で出ていない機能には「0.4.0 から」の印を付ける。
- `dist/README.txt` の大半が動くので、`dist/README.txt` の節を書き替える spec と同じウェーブに置かない（1 行を足すだけの spec も、足す先が動くので棚卸で見る）。引っ越しは 1 つの PR で済ませ、半分だけ移った状態を main に置かない。
- 引っ越しで説明を落とさない。元の節ごとに、行き先の章か、落とす理由を表で残す。
- **GitHub Pages は開発者が有効にする【決まり】**。`/kiro-start` の要件の討議の最初に、次の作業指示をそのまま開発者へ出す（遅くとも設計の討議が終わるまでに済ませる・今の状態は `gh api repos/ekicyou/areka --jq .has_pages` で分かる）:
  1. https://github.com/ekicyou/areka/settings/pages を開く。
  2. 「Build and deployment」の「Source」を「GitHub Actions」にする（枝から公開する形は選ばない）。
  - 有効にしただけでは何も公開されない。頁が出るのは、公開のワークフローが main で初めて成功したとき。
- 公開のワークフローの権限は、公開のジョブにだけ `pages: write`・`id-token: write` を与える。リリースのワークフローとは分ける。
- `README.txt` は BOM つき UTF-8 と今の梱包の判定を保つ。
- 頁の絵は、使ってよいと分かっているゴースト・バルーンだけで撮る。出どころの表示が要る素材は頁にも書く。
- 文は平易な日本語で書き、開発の内輪の語や spec の名前を載せない。

## 案内役（ぱすたさん）

ゴースト「窓際のぱすたさん」（`pasta-in-windows`）の本人。この節は、同じ PC の Claude のセッション「ぱすた開発」（フォルダ `C:\home\maz\git\ghost_dev`）から 2026-12-13 に受けた説明の要点。分からないことは同じセッションに聞く。

- **正本**（読むだけ・ghost_dev は非公開なので、文をこのリポジトリへ写さない）: `C:\home\maz\git\ghost_dev\project\pasta-in-windows\窓際のぱすたさん\doc\` の `characters.md`（人物）・`生成ガイド_ぱすた.md`（声と禁止事項・台詞を書く前に読む）・`評価ガイド_ぱすた.md`（見直し）。
- **声【決まり】**: 一人称は「わたし」、読者は「貴方」、名前はひらがなの「ぱすた」。ですますで短く言い切る。飄々として少し生意気。体験したことのないことを、知っているようには言わない。
- **`doc/pasta-profile.md` は使わない**: 人物・会話の見本・絵の寸法が今のぱすたさんと合わない。直すか、古いと注記するかは要件の議題。
- **人物として書いてよい範囲**【推す】: 公開済みの紹介ページ（https://ekicyou.github.io/ghost_dev/pasta-in-windows/ と `more.html`）に出ていることまで。それ以外の設定は、正本で見かけても頁に書かない。
- **名乗り**【推す】: 初出だけ「窓際のぱすたさん」、あとは「ぱすたさん」。開発者やサポート係とは名乗らせない。
- **最初に出るゴーストは「えも？？」**: 「起動するとわたしが出ます」とは書かない。ぱすたさんへの切り替え方を早い章に置く。
- **掛け合いにしない**【推す】: 一人で案内する。えも？？を脇役にするなら、開発者に決めてもらってから。
- **台詞の置き方**【推す】: 章の頭と終わりに一言ずつ。手順と警告の本文はふつうの文で書き、台詞を読み飛ばしても困らない形にする。利用者に代わって操作を済ませたような台詞と、本当の危険と読み違えられる冗談や持ちネタは書かない（入れ方・更新・Claude Desktop とつなぐ章はとくに）。
- **絵**: 原画と差分は TH 様（今日のタンブラー）。改変を含めて無制限の利用許諾がある（開発者 2026-12-13）ので、マニュアルの頁にも載せてよい。頁に作者の表記を入れる。すぐ使える絵は `C:\home\maz\git\ghost_dev\release\pasta-in-windows\` の `.ukagaka\icon.png`（顔・256×256）と `.ukagaka\preview\sakura.png`（全身・462×462・透過）。表情ごとに切り出した絵は無いので、要るときは種類と大きさを「ぱすた開発」へ頼む。切り出しは肩から上・代替テキストを付ける【推す】。
- **時期**: ぱすたさんの告知は 2026-12-25。この起票に名前を書くのは開発者の了承済み。原稿と絵を main に入れるのも公開日まで待つ【推す】（議題 3）。
- **監修**: 台詞の原稿は「ぱすた開発」が声と設定を下読みする（原稿の絶対パスか本文を送る）。最後に決めるのは開発者。

## 起票の見積もり（main `595c47e8`）
- **触るファイル**: 新しい `book/`・新しい `.github/workflows/manual.yml`・`dist/README.txt`・`README.md`・`dist/winget/` の 2 ロケール・`crates/areka-session/src/alert.rs` とそのテスト・`.claude/skills/release/procedure.md`・`.kiro/steering/structure.md`。`.gitignore`（ブックの出力）。
- **規模**: M（12〜16 タスク）。
- **先に要るもの**: 無し。
- **優先度の区分**: A。
- **要件定義のモデル**: Opus。
- **討議の最初に頼む作業**: GitHub Pages を有効にすること（Constraints の作業指示）。
- **議題**（答えで作業が変わるものだけ）:
  1. 短くした `README.txt` に何を残すか。推し＝起動・終了・困ったときの最初の手当て・記憶の置き場の場所・同梱のバルーン・ライセンス・ブックの URL。
  2. `--help` が開く物。推し＝今のまま隣の `README.txt`（ネットにつながらなくても読める）。`README.txt` に起動オプションの名前と 1 行の説明の一覧を残し、細かい決まりはブックへ移す。
  3. 公開日までの持ち方。推し＝原稿と `dist/README.txt` の引っ越しを 1 つの PR にまとめ、公開日にマージする（main に入れば公開される形を変えずに済む）。待つ間に `dist/README.txt` が動くので、マージの前に取り込み直して引っ越しの表を見直す。
  4. 未公開の機能の印を、リリースの後にいつ外すか。推し＝外さず「0.4.5 から」として残す（古い版の利用者にも役に立ち、`/release` の手順が増えない）。
