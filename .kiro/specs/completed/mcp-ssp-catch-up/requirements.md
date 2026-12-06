# Requirements Document

## Project Description (Input)
areka の MCP は「SSP と同じ 10 本のツールを、同じ定義・同じ答えで出す」ことを約束している（事実の正本は `doc/ssp-mcp/survey.md`、各ツールの定義は保存した SSP 2.9.05 の `tools/list` の逐語）。その後 SSP の MCP は 2.9.42 まで進み、`get_status` と `dump_balloon` の定義と振る舞いが増えた。SSP 向けに MCP のツールを使い慣れたエージェント（ぱすたの開発のセッションなど）が areka に同じ呼び方をすると、答えが違う。

- 困っている人: SSP と areka の両方に MCP でつなぐエージェントと、その道具（pasta の VSCode 拡張など）。
- 今の状況:
  - `get_status` に旗 `scriptbusy` が出ない。台本を送った直後や、積まれた台本の合間に、areka は空（idle）と答える。エージェントは終わったと思って次の台本を送ったり、`dump_balloon` を早く撮ったりする。
  - SHIORI の読み直し（`reload`）の後、SSP では読み込みの間 `get_status` が `talking,scriptbusy` を返すので、エージェントは「`talking` と `scriptbusy` が両方消えるまで待つ」ことで読み込みの終わりを待てる。areka ではこの待ちが早く抜け、直後の `raise_event` が空振りする。
  - `dump_balloon` に引数 `hide` を渡すと、areka は知らない引数として扱う（SSP は印を除いて描き直した絵を返す）。
- 変えたいこと: `get_status` と `dump_balloon` の定義を SSP 2.9.42 と一字違わないものにし、`scriptbusy`（読み直しの間を含む）と `hide` を SSP と同じ意味で答える。保存した `tools/list` と MCP の説明の文書を今の振る舞いに合わせる。

## Introduction

本 spec は、areka の MCP を SSP 2.9.42 の MCP に追いつかせる。SSP 2.9.42 の `tools/list` を 2.9.05 の保存と機械で突き合わせた結果、ツールの数と名前（10 本）は同じで、違いは次の 2 つだけだった（brief.md の Current State）。

1. `get_status` の説明文に旗 `scriptbusy` が増えた。
2. `dump_balloon` の引数に `hide`（文字列の配列）が増えた。

`scriptbusy` の意味は正典（ukadoc SSTP「EXECUTE」の GetStatus・SSP 2.9.39）に書いてある。

- `scriptbusy` は、再生待ちの台本がある、または再生中であることを表す。
- `talking` は、キューにある台本の合間や、台本を受け付けてから再生が始まるまでの間は消えるが、`scriptbusy` は残る。
- 台本を送る要求の応答は、台本をキューへ積んだ後に返るので、その直後に読めば必ず見える。
- SHIORI/3.0 の要求の `Status` ヘッダと `currentghost.status` には加わらない（ゴースト側の判定を変えないため）。

ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_sstp.html#method_execute

正典に書いてない所（旗の並び順・`hide` が空の配列のとき・値の重複と大小文字・読み直しの間の振る舞いなど）は SSP の振る舞いを写す。旗の並び順・`hide` の空の配列と重複は要件の討議の前に SSP の MCP で測った（research.md §9）。読み直しの対象ごとの振る舞いは設計の段の頭で測る（Requirement 3.7）。測るときは、その SSP で動いているぱすたの開発のセッションに一声かける。

用語:

- **宛先のゴースト**: ツールの `ghost_name` で引くゴースト。省いたときは最も後に起きた席のゴースト（今の宛先の決まりのまま）。
- **台本**: ゴーストが再生するさくらスクリプトの 1 本。出どころ（MCP の `sakurascript`、`raise_event` でゴーストが返した台本、ゴースト自身のイベントの台本など）を問わない。
- **再生待ち・再生中**: 台本を受け付けてキューに積んでから、その台本の再生が終わるまでの間。再生の終わりは、areka が今 `talking` を下ろす台本の終わりの時点と同じ。ただし、台本を終わりまで再生して選択肢の選びを待っている間は、再生の終わった後として扱う（SSP の MCP の実測で選択肢の待ちは `choosing` だけ・research.md §9）。
- **読み直し**: `reload` のツール、または台本の `\![reload,…]` で受け付けた、ゴースト・SHIORI・シェル・バルーン・descript の読み直し。
- **読み直しの間**: 読み直しを受け付けてから、読み込みが終わって（成功でも失敗でも）ゴーストが台本とイベントを受け付けられるようになるまでの間。
- **hide の項目**: `dump_balloon` の `hide` に渡せる値。`balloonmarker`（SSTP の印＝SSTP で受けた台本の送り主、または `\![set,balloonmarker]` の文字）と `balloonnum`（`\![set,balloonnum]` の文字）の 2 つ。

## Boundary Context

- **In scope**:
  - `tools/list` の `get_status` と `dump_balloon` の定義を SSP 2.9.42 の逐語へ差し替えること。
  - 保存した `tools/list` の全文を SSP 2.9.42 のものにし、各ツールの定義の逐語の出典をそれに向けること。
  - MCP の `get_status` に `scriptbusy` を出すこと（読み直しの間を含む）。
  - 読み直しの間も `get_status` が `NG:` や無応答にならず答えること。
  - `dump_balloon` が `hide` を受け、検査し、断り、今の状態から描き直した絵を返すこと。
  - `doc/ssp-mcp/survey.md` への 2.9.42 の実測の節と、利用者向けの MCP の説明（`doc/ssp-mcp/areka-tools.md`・`get-status-diff-areka.md`・`dump-images-diff-areka.md` など）の更新。
  - 上のすべての決定論テスト。
- **Out of scope**:
  - SSTP の受信（EXECUTE GetStatus の `scriptbusy`・`SetTimeShift`・`Get(Ghost|Balloon|Shell)(UUID|MetaInfo)List`）。`sstp-receive` の持ち物。
  - バルーンの印（`balloonmarker`・`balloonnum`）を描くこと。`balloon-markers` の持ち物。
  - SHIORI の `Status` ヘッダの語彙（正典の 10 語の写像）を変えること。
  - `talking` など既存の旗の出る条件を変えること。
  - 読み直しでない普通のゴースト切替の途中の `get_status` の答え（今の `NG:` のまま。旗 `changing` は扱わない）。
  - 読み直しの間の `sakurascript`・`raise_event` など、`get_status` 以外のツールの答え（今のまま）。
  - `reload` の直後の `raise_event` が SSP で空振りや時間切れになる弱さを写すこと（写さない）。
  - `get_active_ghost_list` の答えの形を SSP 2.9.42 に合わせること（複数体の並びと宛先の決まりは今のまま）。
  - 実機の走りを受け入れの条件にすること（受け入れは決定論テストで行う。SSP から取るのは 2.9.42 の `tools/list` と、Requirement 3.7 の測りだけ）。
- **Adjacent expectations**:
  - 上流は着地済み。本 spec はその答えの形と取り決めをそのまま使う。
    - `mcp-kanade-tools`・`mcp-get-status`: `get_status` の答えの書式（語をカンマでつなぐ・空なら空の本文・`isError: false`）と宛先の決まり。
    - `mcp-reload`: 読み直しの窓口と、`reload` の答えの文（すぐ返り、`get_status` が答えるのを待つよう書いてある）。
    - `mcp-dump-images`: `dump_balloon` の答えの文と断りの文。
    - `multi-ghost-runtime`: MCP の宛先を席で引く決まり。
  - 下流は、本 spec が用意した物差しをそのまま使う見込み。
    - `sstp-receive`: EXECUTE GetStatus に同じ `scriptbusy` を出す（同じ判定を使う）。
    - `balloon-markers`: 印を描くようになったら、`hide` で印が消える。
  - 並走の順: 同じウェーブ（C35）の `ghost-call`・`windows-rs-boundary-prep`・`idle-memory-growth` と、触るファイルを重ねない（約束の正本は roadmap.md の「ウェーブ編成」と brief.md の最新の再測定の節）。SSP の MCP を測るときは、`idle-memory-growth` の SSP を使う走りと時間をずらす。

## Requirements

### Requirement 1: ツールの定義を SSP 2.9.42 と同じにする

**Objective:** As a SSP と areka の両方につなぐエージェント, I want areka の `tools/list` が SSP 2.9.42 と同じ定義を返してほしい, so that SSP 向けに覚えた呼び方を areka にもそのまま使える

#### Acceptance Criteria

1. When MCP のクライアントが `tools/list` を呼んだとき, the areka shall `get_status` と `dump_balloon` の定義（名前・title・description・inputSchema）を、保存した SSP 2.9.42 の `tools/list` の同じツールと 1 字も違わないものにする。
2. The areka shall 先頭の 10 本の定義と並びを、保存した SSP 2.9.42 の `tools/list` と同じにし、areka 独自のツールをその後ろに今の順で並べる。
3. The areka shall SSP 2.9.42 の `tools/list` の応答の全文（名前・title・description・inputSchema の逐語）を、リポジトリの `doc/ssp-mcp/` に新しいファイルとして保存する。2.9.05 の保存（`tools-list-ssp-2.9.05.json`）は 2.9.05 の調べの記録として消さずに残す。
4. The areka shall 各ツールの定義の逐語の出典の記述と、定義が保存と一致することを確かめるテストを、SSP 2.9.42 の保存に向ける（完了した spec の文書が 2.9.05 の保存を指す記述は直さない）。
5. If 先頭の 10 本のどれかの定義が SSP 2.9.42 の保存と 1 字でも違うとき, then the areka shall テストを失敗させる。

### Requirement 2: `get_status` の `scriptbusy`（台本の待ちと再生）

**Objective:** As a 台本を送るエージェント, I want 台本がキューにある間と再生中は `get_status` に `scriptbusy` が出てほしい, so that 台本の再生が終わったかを SSP と同じ待ち方で判断できる

#### Acceptance Criteria

1. While 宛先のゴーストに再生待ちまたは再生中の台本があるとき, the areka shall MCP の `get_status` の答えに旗 `scriptbusy` を含める。
2. When `sakurascript` が `OK` を返した後、または `raise_event` がゴーストの返した台本を再生する旨の `OK` を返した後に、同じ宛先へ `get_status` を呼んだとき, the areka shall その台本の再生が終わる前であれば、答えに `scriptbusy` を含める（`OK` の直後の 1 回目の `get_status` でも必ず含める）。
3. While キューに積まれた台本と台本の合間（前の台本が終わり、次の台本の再生がまだ始まっていない間）にあるとき, the areka shall `scriptbusy` を外さない。`talking` が外れていても `scriptbusy` は残す。
4. When 宛先のゴーストの再生待ちと再生中の台本がすべて無くなったとき, the areka shall その後の `get_status` の答えから `scriptbusy` を外す。
5. While 宛先のゴーストの台本の再生が `\x` のクリック待ちで止まっているとき, the areka shall その台本を再生中として扱い、`scriptbusy` を外さない。
6. The areka shall `scriptbusy` 以外の旗の出る条件と、答えの書式（語をカンマでつなぐ・何も無ければ空の本文・`isError: false`）を今のまま保つ。
7. The areka shall `scriptbusy` を、答えに含まれる他の旗の後ろ（`balloon(…)` があればその後ろ）に置く。（SSP の MCP で測って確かめた: `talking,balloon(0=0/1=0),scriptbusy`。research.md §9。）
8. Where 2 体以上のゴーストが起きているとき, the areka shall `scriptbusy` を宛先のゴーストの台本だけで決め、他の席のゴーストの台本では立てない。
9. While 宛先のゴーストが台本を終わりまで再生して選択肢の選びを待っているとき, the areka shall その台本のために `scriptbusy` を立てない（再生待ちの別の台本があればその台本で立てる）。

### Requirement 3: 読み直しの間の `get_status`

**Objective:** As a SHIORI を読み直してからシーンを送るエージェント（pasta の VSCode 拡張など）, I want 読み直しの間ずっと `get_status` に `scriptbusy` が立っていてほしい, so that 「`talking` と `scriptbusy` が両方消えるまで待つ」待ち方で、読み込みが終わってからイベントを送れる

#### Acceptance Criteria

1. When areka が宛先のゴーストの読み直しを受け付けたとき, the areka shall 受け付けた直後から読み直しの間が終わるまで、そのゴーストへの `get_status` の答えに `scriptbusy` を含める。`reload` が `OK` を返した直後の 1 回目の `get_status` でも必ず含める。
2. While 読み直しの間にあるとき, the areka shall `get_status` に `NG:` や待ちの上限の断りで答えず、`isError: false` の旗の答えを返す。
3. While 読み直しの間にあるとき, the areka shall `ghost_name` に読み直し中のゴーストの名前を渡した `get_status` を、そのゴーストへの問い合わせとして解決する。`ghost_name` を省いたときの宛先は今の決まり（最も後に起きた席）のまま。
4. When 読み直しの間が終わったとき（読み込みに成功しても失敗しても）, the areka shall それ以降の `get_status` の答えから、読み直しのために立てた `scriptbusy` を外す。読み込みに失敗した後も `scriptbusy` を立てたままにしない。
5. When 読み直しの間が終わって `get_status` から `talking` と `scriptbusy` が両方消えた後に `raise_event` を送ったとき, the areka shall そのイベントを読み込みの終わったゴーストへ届ける（読み直しが原因の空振りや時間切れにしない）。
6. If 読み直しの要求が断られたとき（別の読み直し・切替・更新・インストールの途中など、今の窓口の断り）, then the areka shall その要求のために `scriptbusy` を立てない。
7. The areka shall 読み直しの間の `scriptbusy` を、要求の出どころ（MCP の `reload`・台本の `\![reload,…]`）と対象（ゴースト・SHIORI・シェル・バルーン・descript）を問わず同じに扱う。（SSP の MCP で測ったのは SHIORI だけ。ゴースト・シェル・バルーン・descript は、設計の段の頭で開発者の許可を 1 回ずつ得て SSP の `reload` を測り、research.md §9 に書き足す。測った結果が違っても本項の扱いは変えず、違いを差の一覧に書く。）
8. While 読み直しの間にあるとき, the areka shall `talking` を読み直しのために新たに立てない。SSP は読み直しの直後に `talking,scriptbusy` を返すが（`\![reload,…]` を台本として再生するため）、areka はこの違いを差の一覧に書いて残す。
9. Where 2 体以上のゴーストが起きているとき, the areka shall 読み直しの間の `scriptbusy` を、読み直し中のゴーストへの `get_status` にだけ出し、他の席のゴーストへの答えには出さない。
10. While 読み直しの間にあるとき, the areka shall 答えに `scriptbusy` を必ず含める。`balloon(…)` など `scriptbusy` 以外の旗を答えに含めるかは保証しない（設計で決める）。

### Requirement 4: SHIORI には `scriptbusy` を見せない

**Objective:** As a ゴーストの作者, I want ゴーストが受け取る状態の値に `scriptbusy` が加わらないでほしい, so that 今あるゴーストの判定が変わらない

#### Acceptance Criteria

1. The areka shall SHIORI へ送る要求の `Status` ヘッダに `scriptbusy` を含めない。台本が再生待ちや再生中でも、読み直しの間でも同じ。
2. The areka shall `get_property` で読む `currentghost.status` の値に `scriptbusy` を含めない。
3. The areka shall `Status` ヘッダと `currentghost.status` の値を、本 spec の前と同じ条件・同じ語・同じ並びで出す。

### Requirement 5: `dump_balloon` の `hide`

**Objective:** As a バルーンの絵を撮るエージェント, I want `dump_balloon` に `hide` を渡したら、SSP と同じく印を除いて今の状態から描き直した絵を受け取りたい, so that SSP と areka で同じ引数のまま絵を比べられる

#### Acceptance Criteria

1. When `dump_balloon` が `hide` 無しで呼ばれたとき, the areka shall 今と同じ答え（`OK:balloon of scope <N> as last drawn (...)` の文と絵、または今の `NG:` の断り）を返す。
2. When `dump_balloon` が hide の項目（`balloonmarker`・`balloonnum` の 1 つ以上）だけから成る `hide` で呼ばれ、宛先のバルーンの絵を返せるとき, the areka shall 本文を SSP の実測と同じ `OK:balloon of scope <N> redrawn from its current state without the hidden items (before scaling and transparency)` とし、そのバルーンの今の状態から、指定した項目を除いて描き直した絵（透明を持つ PNG）を返す。
3. When `hide` 付きの `dump_balloon` に答えたとき, the areka shall 画面に出ているバルーンの表示を変えない。
4. The areka shall 2 の絵に、`hide` で指定した項目を描かない。areka がまだ描かない項目（今は 2 つとも）を指定したときは、除くものの無い今の状態の絵を返す。
5. If `hide` の要素に hide の項目でない文字列が含まれるとき, then the areka shall ツールの結果でなく、JSON-RPC のエラー（番号 `-32602`）で断る。番号は SSP と同じにし、`message` の文は areka の今の引数の検査の決まり（理由の文）に従う。SSP は `message` も `data` も `Invalid params` と答えるので、この違いを差の一覧に書く。
6. If `hide` が配列でないとき、または要素に文字列でないものが含まれるとき, then the areka shall 今の引数の検査と同じく JSON-RPC のエラー（番号 `-32602`）で断る。
7. If `hide` 付きの `dump_balloon` の宛先やスコープが見つからないとき（無いスコープ・宛先のゴーストが居ない など）, then the areka shall `hide` 無しのときと同じ `NG:` の断りを返す。
8. When `hide` が空の配列のとき, the areka shall `hide` 無しと同じ答えを返す。（SSP の MCP で測って確かめた: 空の配列は `hide` 無しと同じ `as last drawn` の文。research.md §9。）
9. When `hide` に同じ項目が重なって含まれるとき, the areka shall 1 回だけ指定したのと同じ答えを返す。（SSP の MCP で測って確かめた。research.md §9。）
10. The areka shall hide の項目の綴りを大小文字を問わずに照らし、`BalloonMarker` なども `balloonmarker` と同じに受ける。（SSP の MCP で測って確かめた: `["BalloonMarker"]` を受けて描き直しの文を返した。research.md §9。）

### Requirement 6: 文書を今の振る舞いに合わせる

**Objective:** As a areka の MCP を使う人と、areka を直す開発者, I want 実測の控えと MCP の説明が SSP 2.9.42 と今の areka の振る舞いに合っていてほしい, so that 文書を読んで正しい呼び方と待ち方が分かる

#### Acceptance Criteria

1. The areka shall `doc/ssp-mcp/survey.md` に SSP 2.9.42 の実測の節を足し、少なくとも次を書く: `tools/list` の 2.9.05 との違い（上の 2 つ）、`get_status` の `scriptbusy` の実測（読み直しの直後の `talking,scriptbusy` を含む）、`dump_balloon` の `hide` の実測（成功の文と `-32602` の断り）、2.9.05 から変わっていないと確かめた文言と輸送、SSP の側で直った欠陥（`get_log` の逆斜線・`get_expression_table` の文字化け）。
2. The areka shall 利用者向けの MCP の説明（`doc/ssp-mcp/areka-tools.md` など）に、`scriptbusy` の意味（読み直しの間を含む）、読み直しの後の待ち方（`talking` と `scriptbusy` が両方消えるまで待つ）、`dump_balloon` の `hide` を書く。
3. The areka shall `doc/ssp-mcp/areka-tools.md` の「`ghost_name` を省くと起動中の 1 体」の記述を、2 体以上が起きているときは最も後に起きた席が宛先になる今の決まりに直す。
4. The areka shall SSP との差の一覧（`get-status-diff-areka.md`・`dump-images-diff-areka.md`）に、本 spec で SSP と違うまま残る所と、SSP でまだ測っていない所を行として書く（少なくとも、Requirement 5.5 の `message` の文の違い、Requirement 3.7・3.8 のうち測って確かめなかった所、`hide` に配列でない値を渡したときの SSP の答え〔クライアントが送る前に断るので測れていない〕）。あわせて、`dump-images-diff-areka.md` の「矢印を描かない」の古い行を、矢印の面を重ねる今の振る舞いに直す。
5. The areka shall 保存した `tools/list` を指す文書の記述（`survey.md`・`areka-tools.md`・`get-status-diff-areka.md`・`doc/README.md` など）を、SSP 2.9.42 の保存に向ける。

### Requirement 7: 決定論テスト

**Objective:** As a areka を直す開発者, I want 本 spec の振る舞いを実機なしで繰り返し確かめられるテストがほしい, so that 後の変更で `scriptbusy` や `hide` の答えが黙って崩れない

#### Acceptance Criteria

1. The areka shall 次の時点の `scriptbusy` の有無を、それぞれ決定論テストで固定する。
   - `sakurascript` の `OK` の直後（有り）。
   - キューの台本の合間（有り・`talking` は無し）。
   - `\x` のクリック待ち（有り）。
   - 選択肢の選びの待ち（無し）。
   - `raise_event` が台本を再生する旨の `OK` を返した直後（有り）。
   - すべての台本の再生が終わった後（無し）。
   - 他の席のゴーストだけが台本を再生しているとき（無し）。
2. The areka shall 読み直しの受理から読み直しの間の終わりまで `scriptbusy` が立ち続け、`get_status` が `NG:` にならないこと、終わり（成功と失敗の両方）で外れること、断られた要求では立たないことを、決定論テストで固定する。
3. The areka shall SHIORI へ送る要求の `Status` ヘッダと `currentghost.status` に、台本の再生中と読み直しの間でも `scriptbusy` が出ないことを、決定論テストで固定する。
4. The areka shall `dump_balloon` の `hide` について、成功の文、`hide` 無しの文が変わらないこと、知らない値・配列でない値・文字列でない要素の `-32602` の断り、空の配列・重複・大小文字の扱いを、決定論テストで固定する。
5. The areka shall Requirement 1 の定義の一致を、保存した SSP 2.9.42 の `tools/list` と比べる決定論テストで固定する。
