# Requirements Document

## Project Description (Input)
**誰が困っているか**: 終了の合図 `OnDestroy` で、覚えたことを書き出すゴーストの作者と、そのゴーストを areka で使う利用者。

**今の状況**: ukadoc の `OnDestroy` は「終了が指示された際に発生。[NOTIFY]」で、Reference0 は「リロード時にreload、それ以外は無し（空文字列またはReference0自体が来ない）」。areka が送るのは SHIORI だけの読み直し（`\![reload,shiori]`）のときだけで、終了・ゴーストの切り替え・ゴーストの読み直しでは送らずに SHIORI を降ろす。ゴーストは書き出す機会を失う。

**何を変えるか**: SHIORI を降ろす直前に、`OnDestroy`（NOTIFY・Reference0 なし）を 1 回送る。SHIORI が失敗しても、終了と切り替えは止めない。網羅台帳と互換の対応表も、実際の動きに合わせて直す。

## Introduction
この spec は、終了・切り替え・ゴーストの読み直しで `OnDestroy` を送る働きを足す。基にした資料は `brief.md` で、食い違う所は最後の節（2026-12-23 棚卸60の再測定）に従う。

この spec は文書だけのウェーブで進めている。コードは動かしておらず、SSP での測りもしていない。確かめていないことは「実装の最初に確かめること」に、話し合いで決めたことは「決めたこと」に書いた。

この文書で使う語:

- **降ろす**: SHIORI に unload を指示し、その SHIORI を使い終えること。
- **終了の `OnDestroy`**: この spec で足す、Reference0 を付けない `OnDestroy`。
- **読み直しの `OnDestroy`**: SHIORI だけの読み直しで今も送っている、Reference0＝`reload` の `OnDestroy`。
- **別れの台詞**: `OnClose`・`OnCloseAll`・`OnGhostChanging` の返事の台本。
- **強制の終了**: 別れの台詞を待たずに降ろす終わり方。今は `OnClose` を NOTIFY で送ってから降ろす。OS のシャットダウンと、「すべて終了」で隠れているゴーストには、その前に `OnCloseAll` も NOTIFY で送る。

## Boundary Context
- **In scope**:
  - 下の「SHIORI を降ろす経路」で「送る」とした経路の、終了の `OnDestroy`。
  - 終了の `OnDestroy` に SHIORI が失敗を返したとき、返事をしないときの扱い。
  - OS のシャットダウンで SHIORI を待つ 3 秒の上限との関係。
  - 網羅台帳の `OnDestroy` の行と、`doc/COMPAT_ARCHITECTURE.md` §8 の行の直し、決定論のテスト。
- **Out of scope**:
  - 読み直しの `OnDestroy`（`areka-P0-mcp-reload` で実装済み）の中身と送る時点。
  - SHIORI の故障で降ろすときの `OnDestroy`。
  - `OnClose`・`OnCloseAll`・`OnGhostChanging` のやり取り、別れの台詞の扱い、`OnOtherGhostClosed` を送る時点と中身。
  - OS のシャットダウンの手順の作り直しと、待つ時間の上限の変更。
  - `OnInitialize` など、起こす側のイベント。
- **Adjacent expectations**:
  - SHIORI のエラー応答（400・500 など）を致命の失敗にしない今の決まりを、そのまま使う。
  - SHIORI/2.x の相手への送り方は、着地済みの `shiori2-protocol` の決まり（通知だけのイベントも `GET Sentence` の形で送る）に従う。
  - 「別れの台詞は必ず終了で終わる」という今の決まりは変えない。

### SHIORI を降ろす経路

| # | 経路 | 終了の `OnDestroy` | 要件 |
|---|---|---|---|
| 1 | メニューの「終了」・窓を閉じる指示（最後の 1 体）で、別れの台詞が終わった・台詞が無い・台詞の待ちが上限を超えた | 送る | 1 |
| 2 | 台本の `\-`、`\-` を予約した台本を利用者が止めたとき | 送る | 1 |
| 3 | 複数のうち 1 体だけの終了 | 送る（その 1 体だけ） | 2 |
| 4 | 「すべて終了」（表示中のゴーストと、交代モードで隠れているゴースト） | 送る（1 体ごと） | 2 |
| 5 | アプリの終わりに残っているゴーストの強制の終了・強制退避（Ctrl＋Shift＋左ダブルクリック） | 送る | 2 |
| 6 | メニューや台本からのゴーストの切り替え | 送る（前のゴーストへ） | 3 |
| 7 | `\![reload,ghost]`・ネットワーク更新の後の読み直し・起動中のゴーストへの上書きインストール | 送る | 3 |
| 8 | `\![reload,shiori]` | 足さない（読み直しの `OnDestroy` を送ってある） | 4 |
| 9 | OS のシャットダウン・再起動・ログオフ | 送る（3 秒の上限の中） | 5 |
| 10 | SHIORI の呼び出しの失敗・補助プロセスの異常終了・SHIORI の読み込みの失敗 | 送らない | 6 |
| 11 | areka 自身の異常終了・OS による強制終了 | 送れない（範囲外） | — |

SHIORI を降ろさない操作（シェル・バルーン・`descript` の読み直し、途中で取りやめた切り替え）は、この表に入らない。

### 分かっている SSP の動き

完了した spec の記録を読み直した結果。SSP の版は、`ghost-call` と `multi-ghost-closing` が 2.9.42、`shiori2-protocol` が 2.9.23、`areka-P0-mcp-reload` が 2.9.18。この spec では測り直していない。

| 場面 | 記録 | 出どころ |
|---|---|---|
| 台本の `\-`（2 体のうち 1 体） | `OnDestroy` → unload。`OnClose` は来ない。`OnOtherGhostClosed` は約 0.5 秒前に、残るゴーストへ送られた | `completed/ghost-call/research.md` 9.4 |
| 台本の `\![change,ghost,…]`（切り替えのイベントなし） | `OnDestroy` → unload | 同 9.5、`completed/shiori2-protocol/research.md` 10.5 |
| `\![reload,ghost]` | `OnDestroy`（Reference0 は空）→ unload | `completed/areka-P0-mcp-reload/research.md` 10.2 |
| `\![reload,shiori]` | `OnDestroy`（Reference0＝`reload`）→ unload | 同上 |
| メニューの「終了」・「全て終了」 | `OnClose` → 別れの台詞 → unload。`OnDestroy` の有無は決められない | `completed/multi-ghost-closing/research.md` 10 |

最後の行の記録は、ゴースト「ぱすたさん」のログから取られた。同じ記録は `\-` でも「unload だけ」と書き、1 行目と合わない。このログは、返事の本文があった要求しか残さない（`completed/areka-P0-pasta-in-windows-verification/verification.md` の `OnSecondChange` の項）。そのため、`OnDestroy` が来なかった証拠には使えない。

## Requirements

### Requirement 1: 1 体の終了で `OnDestroy` を送る
**Objective:** As a ゴーストの作者, I want 終了のときに `OnDestroy` を受け取る, so that 覚えたことを SHIORI が降りる前に書き出せる

#### Acceptance Criteria
1. When 利用者が終了を指示して別れの台詞の再生が終わった, the areka shall そのゴーストの SHIORI へ終了の `OnDestroy` を送ってから、SHIORI を降ろす。
2. When 終了のイベントに SHIORI が台本を返さなかった（204）, the areka shall 終了の `OnDestroy` を送ってから、SHIORI を降ろす。
3. If 別れの台詞の再生が今の上限の時間を超えた, then the areka shall 台詞を打ち切り、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
4. When 台本の `\-` で終わる、または `\-` を予約した台本を利用者が止めて終わる, the areka shall `OnClose` を足さずに、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
5. The areka shall 終了の `OnDestroy` を NOTIFY で送り、Reference を 1 つも付けない。
6. The areka shall 終了の `OnDestroy` を、降ろす 1 回につき 1 回だけ送る。
7. The areka shall 終了の `OnDestroy` と unload の間に、同じ SHIORI へほかのイベントを送らない。
8. If SHIORI が終了の `OnDestroy` に台本を返した, then the areka shall その台本を再生しない。
9. When SHIORI/2.x のゴーストを降ろす, the areka shall 終了の `OnDestroy` を、ほかの通知だけのイベントと同じ 2.x の形で送り、返事の台本を再生しない。

### Requirement 2: 複数のゴーストと強制の終了
**Objective:** As a 複数のゴーストを動かす利用者, I want 終わるゴーストのそれぞれが `OnDestroy` を受け取る, so that どの終わり方でも覚えたことが残る

#### Acceptance Criteria
1. When 複数のうち 1 体だけが終わる, the areka shall 終わるゴーストだけに終了の `OnDestroy` を送り、残るゴーストには送らない。
2. When 「すべて終了」が指示された, the areka shall 動いているゴーストの 1 体ごとに、そのゴーストを降ろす直前に終了の `OnDestroy` を送る。
3. While あるゴーストが交代モードで隠れている, when 「すべて終了」が指示された, the areka shall 隠れているゴーストにも、`OnCloseAll` と `OnClose` の NOTIFY の後に終了の `OnDestroy` を送る。
4. When 動いているゴーストを強制の終了で降ろす, the areka shall 今送っている終了の NOTIFY の後に終了の `OnDestroy` を送ってから、SHIORI を降ろす。
5. If 強制の終了が指示された時に、そのゴーストの SHIORI がすでに降りている, then the areka shall 終了の `OnDestroy` を送らない。
6. When ゴーストの起動が終わる前に強制の終了が指示された, the areka shall 今送っている終了の NOTIFY と同じく、`OnInitialize` を送ったかどうかによらず、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
7. When 1 体だけが終わり、残るゴーストへ `OnOtherGhostClosed` を送る, the areka shall その時点・回数・Reference を、この spec の前と同じに保つ。

### Requirement 3: 切り替えとゴーストの読み直し
**Objective:** As a ゴーストの作者, I want 切り替えと読み直しで降ろされるときも `OnDestroy` を受け取る, so that 次に起こされたときに続きから始められる

#### Acceptance Criteria
1. When ゴーストの切り替えで送り出しの台詞の再生が終わった、または台詞が無かった, the areka shall 前のゴーストの SHIORI へ終了の `OnDestroy` を送ってから、SHIORI を降ろす。
2. If 送り出しの台詞の再生が今の上限の時間を超えた, then the areka shall 台詞を打ち切り、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
3. When 切り替えのイベントを送らない指定で切り替える, the areka shall `OnGhostChanging` と `OnClose` を足さずに、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
4. When `\![reload,ghost]`・ネットワーク更新の後の読み直し・起動中のゴーストへの上書きインストールでゴーストを降ろす, the areka shall Reference0 に `reload` を付けない終了の `OnDestroy` を送ってから、SHIORI を降ろす。
5. When 切り替えか読み直しで次のゴーストを起こす, the areka shall 前のゴーストの SHIORI を降ろし終えてから、次のゴーストへ最初のイベントを送る。
6. If 切り替えが取りやめになり、ゴーストが動き続ける, then the areka shall 終了の `OnDestroy` を送らない。
7. If 切り替えの途中で終了が指示された, then the areka shall 終了の手順で降ろす時に、終了の `OnDestroy` を 1 回だけ送る。

### Requirement 4: SHIORI だけの読み直しと重ねない
**Objective:** As a ゴーストの作者, I want `\![reload,shiori]` で `OnDestroy` を 2 回受け取らない, so that 読み直しと終了を取り違えない

#### Acceptance Criteria
1. When `\![reload,shiori]` で SHIORI を降ろす, the areka shall 読み直しの `OnDestroy` だけを送り、終了の `OnDestroy` を足さない。
2. The areka shall 読み直しの `OnDestroy` の Reference0（`reload`）と送る時点を、この spec の前と同じに保つ。
3. If 読み直しの `OnDestroy` を送った後に SHIORI の読み直しが成立せず、ゴーストが動き続けた, then the areka shall 後でそのゴーストを終了か切り替えで降ろす時に、終了の `OnDestroy` を送る。
4. If 読み直しの `OnDestroy` を送った後、読み直しのために降ろす前に終了が指示された, then the areka shall 終了の手順で降ろす時に、終了の `OnDestroy` を送る。

### Requirement 5: OS のシャットダウン
**Objective:** As a PC を落とす利用者, I want シャットダウンでも `OnDestroy` が届き、しかも PC の終了が遅れない, so that 記憶が残り、OS に待たされない

#### Acceptance Criteria
1. When OS がシャットダウン・再起動・ログオフを確定した, the areka shall 動いているゴーストの 1 体ごとに、この spec の前から送っている NOTIFY（`OnCloseAll`・`OnClose`）の後に、終了の `OnDestroy` を送ってから、SHIORI を降ろす。
2. The areka shall 終了の `OnDestroy` の返事を待つ時間を、OS のシャットダウンで SHIORI を待つ合計の上限（ゴーストの数によらず 3 秒）に含め、上限を延ばさない。
3. If 終了の `OnDestroy` の返事を待つ間に 3 秒の上限へ達した, then the areka shall 待つのをやめ、残りの後始末を省かずに続ける。
4. If 3 秒の上限へ達してゴーストを降ろしきれなかった, then the areka shall この spec の前と同じ規則で、そのゴーストだけをきれいに終わらなかったものとして残す。
5. If 終了の `OnDestroy` の返事を待つ間に上限へ達した, then the areka shall 打ち切りの記録に、`OnDestroy` の通知の途中だったことを書く。

### Requirement 6: SHIORI の失敗で終了を止めない
**Objective:** As a 利用者, I want `OnDestroy` にうまく答えないゴーストでも終了と切り替えができる, so that ゴーストの作りのせいで areka が残り続けない

#### Acceptance Criteria
1. If SHIORI が終了の `OnDestroy` にエラー応答を返した, then the areka shall 警告を記録に残し、降ろす手順を続ける。
2. If 終了の `OnDestroy` の往復が失敗した（送れない・返事が今の要求の期限を過ぎた・補助プロセスが終わった）, then the areka shall 失敗を記録に残し、降ろす手順を続ける。
3. If 終了の `OnDestroy` にエラー応答が返ったか往復が失敗した, then the areka shall 終わり方の扱い（終了か切り替えか・故障の告知・終了コード・既定のゴーストへ戻すか）を、`OnDestroy` を送る前に決まっていたものから変えない。
4. When SHIORI の呼び出しの失敗・補助プロセスの異常終了・SHIORI の読み込みの失敗でゴーストを降ろす, the areka shall 終了の `OnDestroy` を送らず、この spec の前と同じ手順で降ろす。
5. If 終了の手順の途中で補助プロセスが終わったことに areka が降ろす手順へ移る前に気づいた, then the areka shall 終了の `OnDestroy` を送らず、この spec の前と同じ扱いで閉じる。
6. When 終了の `OnDestroy` を送る, the areka shall ほかのイベントと同じ送出の記録（メソッド・イベント名・Reference）を残す。

### Requirement 7: 文書を実際の動きに合わせる
**Objective:** As a areka の互換を調べる開発者, I want 台帳と対応表が実際の動きを書いている, so that 古い記述で判断を誤らない

#### Acceptance Criteria
1. When この spec の実装が済んだ, the 網羅台帳 shall `OnDestroy` の行の状態を「実装済み」とし、読み直しの場面・この spec で足した場面・送らない場面（SHIORI の故障）を 1 つの行に書く。
2. When この spec の実装が済んだ, the 互換の対応表（`doc/COMPAT_ARCHITECTURE.md` §8） shall 「areka は閉じるときに `OnDestroy` を送らない」という記述を無くし、`OnOtherGhostClosed` を送る時点の SSP との差と理由を、新しい並びで書く。OS のシャットダウンの手順とゴーストごとに送るイベントの並びを書いた行、網羅台帳の `OnClose` と `OnCloseAll` の行にも、`OnDestroy` を足す。
3. The 互換の対応表 shall ukadoc が書いていない点（送る順・強制の終了と OS のシャットダウンで送ること・故障で送らないこと・Reference0 を付けないこと）を、SSP の記録の有無と分けて書く。
4. The areka のソースの説明 shall `OnDestroy` を読み直しのときだけ送ると読める記述を残さない。

### Requirement 8: 確かめ方と今の動きの保存
**Objective:** As a areka の開発者, I want 決定論のテストで全部の経路を確かめる, so that 終了の手順を直しても前の動きが壊れない

#### Acceptance Criteria
1. The 決定論のテスト shall 「SHIORI を降ろす経路」の 1〜10 のそれぞれについて、終了の `OnDestroy` の有無・回数・unload との順を確かめる。
2. The 決定論のテスト shall `OnDestroy` へのエラー応答・往復の失敗・3 秒の上限への到達のそれぞれで、降ろす手順が最後まで進むことを確かめる。
3. The 既存の終了と切り替えのテスト shall 1 本も削られず、変える所は、`OnDestroy` の 1 回が増えることによる期待値、それを受け取るためのテストの足場、型とログの名前の変更に伴う書き直しだけにとどまる。確かめる中身は弱めない。
4. The areka shall 終了の `OnDestroy` を送るために、終了・切り替え・読み直しを画面の更新 1 回分遅らせる待ちを足さない。

## 実装の最初に確かめること

どれも、この文書を書いた時点では確かめていない。1〜3 は Windows と SSP が要り、SSP 自身の SHIORI の記録（`shiori.log`）で見る。ぱすたさんのログは使わない。

1. メニューの「終了」（最後の 1 体・複数のうちの 1 体）と「全て終了」で、SSP が `OnDestroy` を送るか。送るなら、`OnClose` の後で unload の直前か。Reference0 は付くか。
2. メニューからのゴーストの切り替えで、`OnGhostChanging`・送り出しの台詞・`OnClose`・`OnDestroy`・unload がどの順か。
3. メニューの「終了」で複数のうち 1 体を閉じたとき、`OnOtherGhostClosed` と `OnDestroy` のどちらが先か。
4. OS のシャットダウンで SSP が `OnDestroy` を送るか。測れなければ、測れなかったと書いて「決めたこと」の 1 のとおりに進める。
5. 手元のゴースト（emo2・里々・YAYA・華和梨の検体）が、終了の `OnDestroy` の後にふつうに unload できるか。
6. OS のシャットダウンで、2 体を動かしたときに `OnDestroy` を足しても 3 秒に収まるか。降ろすときに記憶を書き出すゴーストの書き出しが、`OnDestroy` に時間を取られて途中で切れないか。

結果が要件と違うときの直す所:

- `OnDestroy` を送る順が違う（unload の直前でない）→ 要件 1.1・1.7・3.1 を直す。手順の骨組みが変わるので、実装を止めて開発者に報告する。
- SSP がメニューの終了で送らない → ukadoc の「終了が指示された際に発生」に従って送り、SSP との差を §8 に書く。要件は変えない。
- Reference0 の形が違う → 要件 1.5 を直す。

## 決めたこと

2026-12-23 の要件の話し合いで、開発者が全部を推奨案で承認した。

1. **強制の終了と OS のシャットダウンでも送る**（要件 2.3〜2.5・5）。今も `OnClose` を NOTIFY で送る経路なので、終了が指示されたと読む。`OnDestroy` が 3 秒の上限を先に使い、降ろすときの書き出しが間に合わなくなるおそれは受け入れ、実装の最初に 2 体で測る。
2. **SHIORI の故障では送らない**（要件 6.4・6.5）。失敗した相手へもう 1 回往復すると、返事をしない相手を期限まで待つおそれがある。
3. **`OnOtherGhostClosed` は今の順を保つ**（要件 2.7・7.2）。SSP は `OnOtherGhostClosed` → `OnDestroy` → unload、areka は `OnDestroy` → unload → `OnOtherGhostClosed` になる。差は §8 に書く。
4. **Reference0 は付けない**（要件 1.5・3.4）。SSP は `\![reload,ghost]` で空の Reference0 を送った。ukadoc はどちらも認める。areka の `OnInitialize` の送り方と揃える。
5. **`OnDestroy` だけの短い期限は作らない**（要件 6.2）。OS のシャットダウンのほかは、今の要求の期限（既定 60 秒）まで待つ。返事をしない SHIORI では、終了がその分だけ延びうる。
6. **更新の後の読み直しと上書きインストールでも送る**（要件 3.4）。SSP の記録は無い。`\![reload,ghost]` と同じに扱う。
7. **`OnDestroy(reload)` の後で終了が割り込んだときも、終了の `OnDestroy` を送る**（要件 4.3・4.4）。降ろす理由が読み直しでなく終了に変わったため。
8. **`OnDestroy` へのエラー応答は警告に残す**（要件 6.1）。areka は今、NOTIFY への返事の状態を読まない。`OnDestroy` に限って読む。
9. **起動が終わる前の強制の終了でも送る**（要件 2.6）。今の `OnClose` と同じ扱いにし、例外を作らない。
