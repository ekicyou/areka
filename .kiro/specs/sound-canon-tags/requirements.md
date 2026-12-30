# Requirements Document

## Project Description (Input)

- **困っている人**: 効果音や BGM を持つゴーストの作者と、そのゴーストを使う利用者。ノベルを作る SHIORI の pasta も、曲・効果音・声を正典の音のタグで鳴らす（pasta の取り決めの依頼 04「音」）。
- **今の状況**:
  - さくらスクリプトの正典には音を鳴らすタグ（`\_v`・`\_V`・`\8`・`\![sound,…]`）があるのに、areka は何も鳴らさない。`\_v`・`\_V`・`\8` は意味の無いタグとして素通りし、`\![sound,…]` は受け手が居ない。
  - 音のプロパティ（`currentghost.sound…`）は名前が登記してあるだけで、値が無い。
  - 音を鳴らす土台 `flele`（4 系統・ループ・フェード・加工・WMA の読み取り）は着地したが、areka のどこからも使われていない。
- **変えたいこと**:
  - 正典の音のタグが、SSP と同じ意味で鳴り、止まり、待つ。
  - `\_V`・`\![sound,wait]` の待ちが台本の時計の上で正確に効き、進めたときや中断でも食い違わない。
  - 音のプロパティが本物の値を返し、書き込みの効く 3 つは書き込みで動く。
  - 音が鳴らない・ファイルが無い・形式が読めないときも、areka は落ちず、記録を残して先へ進む。
- 詳細は同じフォルダの `brief.md`（末尾の日付つきの節が最新）。`provisional-design.md` と `provisional-design-validation.md` は `flele` より前の暫定の設計と検証で、背景としてだけ読む。

## Introduction

本書は、正典の音のタグとプロパティを、音の土台 `flele` へつなぐときの働きを決める。

例:

- ふつうのゴースト: `\0\_v[se/door.wav]\_Vただいま。` 扉の音が鳴り終わってから「ただいま。」が出る。
- ノベル: `\![sound,loop,bgm/rain.mp3]\![sound,option,bgm/rain.mp3,--volume=60]\![sound,play,se/thunder.wav]\0雨だ。` 雨の曲が最初の音から音量 60 で繰り返し鳴り、雷が 1 回重なる。

正典は ukadoc で、2026-12-30 に 2 か所で引いた。写しは MCP の ukadoc、公開ページは `https://ukatech.shillest.net/ukadoc-spec/` の `list_sakura_script.html`・`list_propertysystem.html`・`list_shiori_event.html` である。音のタグ 12 項目・オプションの注記・プロパティの項目は、読んだ範囲で 2 つが一致し、写しの古さによる食い違いは見つからなかった。正典に文が無い点は、末尾の「決めた論点」の表のとおりに決めた。SSP の実機では 1 つも測っていない。

### 用語

- **音**: 音のタグかプロパティの書き込みで開かれ、まだ閉じられていないメディア 1 つ。再生中・一時停止中・先読みだけの物を含む。
- **要素名**: 台本に書いたファイル名の綴りそのもの。
- **単発**: `\_v`・`\8`・`\![sound,play,…]` で鳴らした音。**ループ**: `\![sound,loop,…]` で鳴らした音。areka は、曲・効果音・声を見分けず、この 2 つだけを見分ける。
- **先読みの音**: `\![sound,load,…]` で開き、まだ鳴らしていない音。
- **音の待ち**: `\_V` と `\![sound,wait]`。
- **流れ**: 主のトークか、パラレルの流れ。
- **記録**: ログの警告。1 つの出来事につき 1 行とし、音の土台が同じ出来事をもう警告しているときは重ねて書かない。メッセージボックスは出さない。

### オプションの一覧

写しと公開ページの両方の「sound play/load/option のオプション」に、次の 12 個が在る。

| オプション | 本書での扱い | 範囲の外・読めない値 |
| --- | --- | --- |
| `--volume=0～100` | 効かせる | 端の値に収めて記録・読めなければそのオプションだけ無視して記録 |
| `--balance=-100～100` | 効かせる | 同上 |
| `--rate=1～10000` | 効かせる。上限は土台の 400（正典も「400程度以上(435以上)はエラーになる場合が多い」と書く） | 同上 |
| `--seektime=時刻` | 効かせる | 要件 5 |
| `--eq=ゲイン:ゲイン:…` | 効かせる | ゲインは ±24 dB の端に収める。個数の誤りと読めない値は、指定の全体を無視して記録（要件 4） |
| `--eq-preamp=ゲイン` | 効かせる | `--volume` と同じ（±24 dB） |
| `--window`・`--noclose`・`--sound-only` | 効かせない（動画とシークバーの窓は範囲の外）。記録して音は鳴らす | — |
| `--spectrum`・`--spectrum-bands`・`--spectrum-hold`・`--spectrum-skipbusy` | 効かせない（ロードマップの覚え書き「音」へ送ってある）。記録して音は鳴らす | — |

brief に無かったのは `--noclose`・`--spectrum-skipbusy`（2.9.33）と、`--spectrum`・`--eq` に付く細かい項目である。

### プロパティの一覧

入口は `currentghost.sound.count`・`currentghost.sound(要素名).葉`・`currentghost.sound.index(ID).葉` の 3 つ、葉は次の 18 個である。葉の全部の一覧は公開ページから取り、写しで 18 個とも同じ項目が在ることを確かめた。登記済みの 18 葉（`crates/areka-sylphya/src/vocab/dotted.rs` の `SOUND_PROP_NAMES`）とも一致する。

| 葉 | 値 | 書き込み |
| --- | --- | --- |
| `name` | 要素名 | — |
| `path` | 解決後のフルパス | — |
| `id` | プロセスの中で一意の番号 | — |
| `position` | 今の位置（ミリ秒）。分からなければ -1 | `--seektime` と同じ |
| `duration` | 全体の長さ（ミリ秒）。分からなければ -1 | — |
| `playing` | 再生中なら 1（一時停止中も 1）、ほかは 0 | 1＝鳴らす・0＝止める |
| `pause` | 一時停止中なら 1、ほかは 0 | 1＝一時停止・0＝再開 |
| `preload` | 先読みで開かれた物なら 1、ほかは 0 | — |
| `loop` | ループなら 1、ほかは 0 | — |
| `error` | その音を閉じなかった直近の失敗（断ったオプション・移せなかった位置）の文。無ければ空文字列。閉じた音の失敗は一覧に残らないので、`OnSoundError` で知らせる | — |
| `meta.title`・`meta.artist`・`meta.albumartist`・`meta.album`・`meta.genre`・`meta.year`・`meta.track`・`meta.artwork` | `flele-music-formats` の読み出しが返した値。`meta.artwork` は取り出した画像のファイルのパス。取れない値と、読み出しが無い間は「取得できなかった」として返す（論点 4） | — |

### 系統と pasta の取り決め

`flele` は BGM・ボイス・効果音・環境音の 4 系統を持つ。pasta の取り決めは「ベースウェアは区分を持たない」と書く。本書は次のとおり両立させる（論点 1）。2026-12-30 に、pasta のリポジトリ（main `27eb102`・取り決めの版 2）を読む別のセッションへ相談し、この形なら取り決めの版を上げずに採れるという答えを得た。答えは親のセッションを通した伝聞で、取り決めの原文とは照らしていない。

- ループは BGM、単発は効果音の系統に入れる。タグに系統を指す書き方は足さない。
- 系統とマスターの音量は 100 のまま変えない。ボイスの系統には何も入れないので、声に合わせて BGM を下げる働き（ダッキング）は起きない。
- `flele` は、どの系統でも複数の音を同時に鳴らし、BGM を 1 曲に絞ることも、自動でクロスフェードすることもない（`crates/flele/README.md` の系統の節で確かめた）。
- 出し直しで止める相手は、系統ではなく、ループか単発かで決める。
- 申し送り: pasta は環境音も `loop` で鳴らし、効果音の区分の音量を掛ける。後で系統の音量を利用者に見せると、環境音が BGM の側で動いて食い違うので、そのときに系統の分け方を見直す。
- 結果として、聞こえる音量は `--volume` だけで決まり、SHIORI が区分の音量を掛け合わせた値のとおりに聞こえる。

## Boundary Context

- **In scope**:
  - 音のタグ: `\_v`・`\_V`・`\8`・`\![sound,play／load／loop／stop／pause／resume／wait／option]`。
  - 上の表で「効かせる」としたオプション。
  - `currentghost.sound…` の値と、`playing`・`pause`・`position` の書き込み。`meta.…` は、`flele-music-formats` の読み出しをプロパティへつなぐ。
  - 音のイベント `OnSoundStop`・`OnSoundLoop`・`OnSoundError`。
  - 出し直しの印 `\![play,again]` で単発を止めること。
  - ゴーストを降ろすときの後始末、失敗の記録、決定論のテスト。
- **Out of scope**:
  - 音楽 CD（`\![sound,cdplay]`）・動画・シークバーの窓・スペクトラムと `OnSoundSpectrum`・URL の再生。
  - 曲のタグをファイルから読む機能そのもの（`flele-music-formats`）と、`SAORI` の `MediaInfo`。
  - 曲のフェード（`sound-fade-directive`）、声と台詞の結び付き（`talk-linked-voice`）、口パク（`voice-lip-sync`）、読める形式を増やすこと（`flele-music-formats`）。
  - 系統の音量・ミュートの設定画面と、系統を指す独自の書き方。
- **Adjacent expectations**:
  - `flele`（着地済み）: 再生・デコード・終わりの時刻の知らせを持つ。areka を知らない。
  - `talk-script-metadata`（着地済み）: 台本を実行したゴーストの置き場と、相対パスの解き方を持つ。
  - `parallel-visual-script`（着地済み）: 音のタグと `\_V` をパラレルの流れに書ける物としている。本書は、パラレルの流れから届いた物も主のトークと同じに受ける。
  - `talk-fast-forward`: 進める働き・既読スキップモード・出し直しの印の「先頭に在るか」の判定を持つ。進めるときに音の待ちを通り過ぎさせるのも同 spec で、本書は音の側が食い違わないことを受け持つ。
  - `backlog-marks-rollback`（文書は着地済み）・`talk-fast-forward`: 出し直しの印が先頭に在るかの判定と、先頭でない印の警告は、先に着地した spec が台本の組み立ての所に 1 つだけ作り、後の spec はそれを使う。先頭の終わり方は `backlog-marks-rollback` の設計の `head_len` の表に従う。
  - `flele-music-formats`: 曲のタグの読み出しの口を持つ。先に着地していれば本書がプロパティへつなぎ、本書が先なら同 spec の側でつなぐ。
  - `sakura-time-directives`・`property-catalog-lists`: `\![sound,wait]` と音のプロパティの、網羅台帳の持ち主になっている。実装を始めるときに本書へ付け替える。文書だけの段では台帳に触らない。
  - pasta: 同じ曲を打ち直さないこと・止めるときに名前を付けることは SHIORI が守る決まりで、本書の要件にしない。

### 土台（flele）の口の確かめ

公開の口（`crates/flele/src/api.rs`・`types.rs`・`status.rs`）と README を、要件ごとに読んで照らした。動かしてはいない。

| 働き | flele の口 | 足りるか |
| --- | --- | --- |
| 鳴らす・ループ・止める・一時停止・再開・重ねる | `play`・`Looping::Whole`・`stop`・`pause`・`resume` | 足りる。同時に開ける音は 64、効果音は 32 |
| 先読み | `PlayRequest::paused` と `resume` | 単発は足りる。**開いた後にループの有無を変える口は無い**ので、先読みの音を `loop` で鳴らすには開き直しが要る |
| 音量・バランス・速度・EQ・プリアンプ | `PlayRequest` の欄と `set_…` | 足りる（速度は 400 まで） |
| 始まりの位置 | `PlayRequest::start` | 移動できない形式では、土台が警告を出して先頭から鳴らす。長さの外の位置は、先頭からにならず、**音そのものが失敗で終わる**。要件 5 の 7 には areka の側の鳴らし直しが要る |
| 位置の移動 | `seek` | 相対指定で先頭より前へ出ると 0 に収めずに**断られる**。要件 5 の 4 には areka の側の置き換えが要る |
| 移動の失敗の理由 | `Error::OutOfRange`・`NotSeekable` | 長さの分からない形式では、読み取りの失敗も「範囲の外」で返る。本書はどの理由でも同じに扱うので、種類を足さなくてよい |
| `loop` の直後の `option` を最初の音から効かせる | 命令は送った順に処理される | **2 つの命令をまとめて当てる口は無い**。間に鳴り始めないようにするのは areka の側で行う（一時停止で開く方法が在る） |
| 音の待ち | `Notice::Ended` の時刻（`dola` と同じ物差し） | 足りる。ただし土台が異常終了すると、知らせなしに音が終わる。待ちが止まったままにならないよう areka の側で受ける。最後まで鳴った終わりの時刻の細かさは、ふつう 10 ミリ秒 |
| `position`・`duration` | `status` | 値は足りる。長さは、WMA のほか、エンコーダーの印の無い MP3 でも分からない。ただし返事は後から届く形で、**待たずに今の値を読む口は無い**。areka のプロパティの読み手は、ほかのスレッドの返事を待たない約束（`crates/areka-sylphya/src/pull.rs` の `PullSource`）なので、設計で埋める |
| `error` | `EndReason::Failed` の文、`Error` | 足りる |
| `meta.…` | 無し | **無い**。`flele-music-formats` が足す見込み |

## Requirements

### Requirement 1: 音のタグで鳴らす
**Objective:** As a ゴーストの作者, I want 正典のタグで音を鳴らせること, so that SSP 向けに書いた台本の効果音と曲が areka でも鳴る

#### Acceptance Criteria
1. When `\_v[ファイル名]` か `\![sound,play,ファイル名,オプション…]` を再生する, the areka shall そのファイルを単発として 1 回鳴らす。
2. When `\8[ファイル名]` を再生する, the areka shall そのファイルを単発として 1 回鳴らす。
3. When `\![sound,loop,ファイル名]` を再生する, the areka shall そのファイルを、止められるまで繰り返して鳴らす。
4. The areka shall wav・mp3・wma に加えて、音の土台が読める形式（Ogg Vorbis・FLAC）も同じタグで鳴らす。
5. When 鳴っている音と同じ要素名の単発を鳴らす, the areka shall 前の音を止めずに重ねて鳴らす。（論点 7）
6. When 鳴っているループと同じ要素名を `\![sound,loop,…]` で鳴らす, the areka shall 前のループを止めて先頭から鳴らし直す。（論点 7）
7. The areka shall 要素名の違うループどうし、ループと単発を、同時に鳴らす。
8. If `\![sound,loop,ファイル名]` にオプションが付いている, the areka shall オプションを無視して記録し、ループを鳴らす。（論点 7）
9. When 音のタグを再生する, the areka shall ファイルを開いて読む間も、台本の再生と画面の更新を止めない。
10. When パラレルの流れの中の音のタグを再生する, the areka shall 主のトークに書いたときと同じに働かせる。
11. The areka shall 要素名・オプションのほかに、系統を指す独自の書き方を受けない。
12. The areka shall 音の土台の系統とマスターの音量を 100 に保ち、`--volume` に書かれた音量を変えない。`--volume` の無い音は 100 で鳴らす。（論点 1）

### Requirement 2: ファイルを探す
**Objective:** As a ゴーストの作者, I want 相対パスの基準が決まっていること, so that ゴーストのフォルダの中の音を確実に指せる

#### Acceptance Criteria
1. When `\_v` か `\![sound,…]` のファイル名が相対パスである, the areka shall 台本を実行したゴーストの `ghost/master` だけから探す。
2. When `\8` のファイル名が相対パスである, the areka shall 台本を実行したゴーストの `ghost/master`、ゴーストの最上位のフォルダの順に探す。（論点 6）
3. When ファイル名が絶対パスである, the areka shall そのパスのファイルを使う。
4. The areka shall 拡張子を補わず、書かれた綴りのとおりに探す。
5. If ファイルが見つからない、または相対パスの基準になるゴーストが分からない, the areka shall 音を開かず、書かれた名前と理由を記録し、台本を先へ進める。
6. If ファイル名の無い `\_v`・`\8`・`\![sound,play]`・`\![sound,loop]`・`\![sound,load]`・`\![sound,option]` を再生する, the areka shall 何もせずに記録する。

### Requirement 3: 止める・一時停止・再開
**Objective:** As a ゴーストの作者, I want 鳴っている音を名前で操作できること, so that 場面に合わせて曲を止めたり続けたりできる

#### Acceptance Criteria
1. When `\![sound,stop,ファイル名]` を再生する, the areka shall 要素名が一致する最も新しい音を止めて閉じる。（論点 7）
2. When `\![sound,pause,ファイル名]` を再生する, the areka shall 要素名が一致する最も新しい音を今の位置で一時停止する。
3. When `\![sound,resume,ファイル名]` を再生する, the areka shall 要素名が一致する最も新しい音の一時停止を解き、止めた位置から鳴らす。
4. When ファイル名を省いた `\![sound,stop]` を再生する, the areka shall そのゴーストの音を、先読みの音も含めて全部閉じる。
5. When ファイル名を省いた `\![sound,pause]` か `\![sound,resume]` を再生する, the areka shall そのゴーストの再生中の音を全部一時停止するか、全部再開する。
6. The areka shall 要素名を、半角の英字の大小を区別せずに比べ、ループと単発を区別せずに、そのゴーストの音の全部から探す。（論点 8）
7. If 要素名の一致する音が無い, the areka shall ほかの音を変えずに記録する。
8. When ファイルを開いている途中の音に、停止・一時停止・オプションの変更が届く, the areka shall 書いた順に当て、停止した音を後から鳴らさない。

### Requirement 4: 先読みとオプション
**Objective:** As a ゴーストの作者, I want 音量などを鳴らす前にも途中にも変えられること, so that 台詞の邪魔をしない大きさで鳴らせる

#### Acceptance Criteria
1. When `\![sound,load,ファイル名,オプション…]` か、その別名の `\![sound,preload,ファイル名,オプション…]` を再生する, the areka shall ファイルを先読みし、鳴らさずに待たせる。（論点 11）
2. When 先読みの音と同じ要素名を `\![sound,play,…]` か `\_v` で鳴らす, the areka shall 先読みの音を、先読みのときのオプションで鳴らし始める。`play` に書かれたオプションは、先読みのときの値より優先する。
3. When 先読みの音と同じ要素名を `\![sound,loop,…]` で鳴らす, the areka shall 先読みのときのオプションを引き継いで、ループとして鳴らす。
4. If 先読みの音と同じ要素名を、もう一度 `\![sound,load,…]` で開く, the areka shall 今の先読みの音を変えない。
5. When `\![sound,option,ファイル名,オプション…]` を再生する, the areka shall 要素名が一致する最も新しい音の、書かれたオプションだけを変え、書かれていない値を変えない。
6. When `\![sound,loop,ファイル名]` か `\![sound,play,ファイル名,…]` と、待ちを挟まずに続く同じ要素名の `\![sound,option,…]` を再生する, the areka shall そのオプションを最初の音から効かせる。
7. If `--volume`・`--balance`・`--rate`・`--eq-preamp` か `--eq` のゲインが範囲の外である, the areka shall 近い方の端の値を使い、記録する。
8. If `--eq` の個数が 5・10・15・31 のどれでもない、または読めない値を含む, the areka shall `--eq` の指定の全体を無視して今の設定を保ち、記録と `error` に残す。イベントでは知らせない。（論点 12）
9. When 値が空の `--eq=` を受ける, the areka shall 全部の帯域を 0 dB に戻す。
10. If 数として読めない値・知らないオプション・本書で効かせないオプションが在る, the areka shall そのオプションだけを無視して記録し、音とほかのオプションを効かせる。
11. When 前に鳴らした音と同じファイルを新しく鳴らす, the areka shall 前の音のオプションを引き継がない。

### Requirement 5: 位置を指定する
**Objective:** As a ゴーストの作者, I want 再生の位置を時刻で指せること, so that 曲の途中から鳴らしたり巻き戻したりできる

#### Acceptance Criteria
1. When `play` か `load` に `--seektime=時刻` が付いている, the areka shall その位置から鳴らすか、その位置で待たせる。
2. When `option` に `--seektime=時刻` が付いている, the areka shall 再生中の音をその位置へ移して鳴らし続け、一時停止中と先読みの音は位置だけを移して鳴らさない。
3. The areka shall 時刻を、`:` を含まなければミリ秒の整数、含めば `[[時:]分:]秒[.ミリ秒]` として読み、小数点から 4 桁目より後ろを切り捨てる。
4. When 時刻の頭に `@` が付いている, the areka shall 今の位置からの差として読み、結果が先頭より前になるときは先頭へ移す。（論点 10）
5. If 時刻が読めない、または `@` の無い負の値である, the areka shall 先頭として扱い、記録する。
6. If 再生中・一時停止中・先読みの音の位置を移せない（形式が移動に対応しない・位置が音声の外・読み取りの失敗）, the areka shall 今の位置のまま続け、記録する。
7. If `play` か `load` の始まりの位置を使えない, the areka shall 先頭から鳴らすか先頭で待たせ、記録する。
8. The areka shall 長さの分からない形式（WMA など）でも、理由を見分けずに 6 と 7 のとおりに扱う。

### Requirement 6: 音が終わるまで待つ
**Objective:** As a ゴーストの作者, I want 音が鳴り終わってから台詞を続けられること, so that 効果音と台詞の間合いをそろえられる

#### Acceptance Criteria
1. When 流れが `\_V` か `\![sound,wait]` に着く, the areka shall その時に鳴っているそのゴーストの単発が全部終わるまで、その流れだけを待たせる。（論点 5）
2. The areka shall 同じ台本で待ちより前に書かれた単発を、ファイルを開いている途中でも待つ相手に数える。
3. The areka shall ループ・先読みの音・一時停止中の音・待ちに入った後に鳴り始めた音を、待つ相手に数えない。
4. If 待つ相手が居ない, the areka shall 待たずに進み、後ろのタグの時刻を変えない。
5. When 待つ相手が全部終わる, the areka shall 最後の音が終わった時刻を起点に、後ろのタグを台本に書いた間隔のとおりに再生する。知らせが遅れて届いたときは、過ぎた分だけ進める。
6. When 待つ相手が止められる・失敗する・一時停止される, the areka shall その音を待つ相手から外す。
7. When 待っている流れが置き換え・中断・終了で無くなる, the areka shall その待ちを捨て、鳴っている音を止めない。
8. If 待ちが音の終わりより先に解かれた後で、その音の終わりが届く, the areka shall 同じ流れの後の待ちや、ほかの流れの待ちを解かない。
9. When 終了かゴーストの切り替えが受け付けられた時に再生中だった主のトークが、音の待ちに居る、または後で着く, the areka shall 待ちを切ってそのトークを終わらせ、鳴っている音は止めない。別れの挨拶の中の待ちは切らない。（論点 14）

### Requirement 7: 進める・既読スキップ・出し直しでの音
**Objective:** As a ノベルの作者, I want 進めても音の決まりが変わらないこと, so that 読む速さによって曲や効果音の状態が食い違わない

#### Acceptance Criteria
1. While トークが進められている、または既読スキップモードが入っている, the areka shall 鳴っている音を速めも飛ばしもせず、時間で進める。
2. When 進めたことで音のタグをまとめて通り過ぎる, the areka shall 単発も含めて全部のタグを書いた順に当てる。
3. When 進める働きが音の待ちを解く, the areka shall 待っていた音を鳴らし続ける。
4. When 台本の先頭の出し直しの印 `\![play,again]` を再生する, the areka shall そのゴーストの再生中・一時停止中・開いている途中の単発を全部止め、ループと先読みの音を止めない。
5. When 出し直しの印の後ろに音のタグが続く, the areka shall 印で単発を止めてから、続くタグを当てる。
6. The areka shall 出し直しの印を、音のほかの受け手（バックログや、パラレルの流れを止める係など）も、主のトークに書かれた同じ 1 つの印から受け取れるようにする。
7. If 出し直しの印が台本の先頭に無い, the areka shall 単発を止めずに台本の残りを再生し、印 1 つにつき 1 回だけ記録する。（論点 2・`backlog-marks-rollback` の設計と同じ）

### Requirement 8: 音とゴーストの寿命
**Objective:** As a 利用者, I want 音がいつ止まるかが決まっていること, so that 居なくなったゴーストの曲が鳴り続けない

#### Acceptance Criteria
1. When トークが終わる・新しいトークに置き換わる・利用者に中断される, the areka shall 鳴っている音を止めない。
2. When パラレルの流れが終わる、または止められる, the areka shall その流れが鳴らした音を止めない。
3. When ゴーストを降ろす（終了・別のゴーストへの切り替え・ゴーストか SHIORI の読み直し）, the areka shall そのゴーストの音を全部閉じる。別れの挨拶の間は鳴らし続ける。（論点 13）
4. When シェルかバルーンを切り替える, the areka shall 音を止めない。
5. While 2 体以上のゴーストが動いている, the areka shall タグ・プロパティ・音の待ちを、台本を実行したゴーストの音だけに効かせる。

### Requirement 9: 音のプロパティを読む
**Objective:** As a ゴーストの作者, I want 鳴っている音の状態を読めること, so that 曲の位置や再生の有無に合わせて台詞を変えられる

#### Acceptance Criteria
1. When `currentghost.sound.count` が読まれる, the areka shall そのゴーストの、閉じられていない音の数を返す。一時停止中と先読みの音も数える。
2. When `currentghost.sound(要素名).葉` が読まれる, the areka shall 要素名が一致する最も新しい音の値を返す。
3. When `currentghost.sound.index(ID).葉` が読まれる, the areka shall 新しく開いた順に 0 から数えた ID 番目の音の値を返す。
4. If 要素名の一致する音が無い、または ID が範囲の外である, the areka shall 値の無いプロパティと同じに扱う。
5. The areka shall 「プロパティの一覧」の表のとおりに、18 個の葉の値を返す。
6. When 鳴っている音の `position` が読まれる, the areka shall 読まれた時点の位置をミリ秒で返す。
7. If 音の位置か長さが分からない, the areka shall その葉に -1 を返す。
8. When `meta.` で始まる葉が読まれる, the areka shall その音のファイルから読み出した値を返す。値がファイルに無い・読めない・まだ読み終わらない・読み出しの機能が無いときは、値の無いプロパティと同じに扱う。（論点 4）
9. When 音のプロパティが読まれる, the areka shall 音の読み込みや再生の完了を待たずに答える。
10. When `name` が読まれる, the areka shall 台本に書かれた綴りを、大小も含めてそのまま返す。（論点 8）
11. While 音が先読みだけで鳴っていない, the areka shall `playing` と `pause` に 0 を返す。
12. While 単発かループのファイルを開いている途中である, the areka shall `playing` に 1 を返す。
13. When `meta.artwork` の画像を取り出す, the areka shall 一時ファイルに書いてそのパスを返し、ゴーストを降ろすときに消す。

### Requirement 10: 音のプロパティへ書き込む
**Objective:** As a ゴーストの作者, I want プロパティの書き込みで音を操作できること, so that タグと同じ操作を値の形でも書ける

#### Acceptance Criteria
1. When `pause` に 1 か 0 が書き込まれる, the areka shall `\![sound,pause,要素名]` か `\![sound,resume,要素名]` と同じに働く。
2. When `playing` に 0 が書き込まれる, the areka shall `\![sound,stop,要素名]` と同じに働く。
3. When `playing` に 1 が書き込まれる, the areka shall その音のループかどうかの指定を保って、`\![sound,play,要素名]` と同じに働く。一致する音が無いときも、同じタグとしてファイルを鳴らす。（論点 9）
4. When `position` に値が書き込まれる, the areka shall `\![sound,option,要素名,--seektime=値]` と同じに働く。
5. When `currentghost.sound.index(ID)` の形で書き込まれる, the areka shall その音と同じ要素名の、最も新しい音に効かせる。
6. If 値が読めない、または `playing` に 1 を書くほかの書き込みで対象の音が無い, the areka shall 音を変えずに記録する。`position` の読めない値は要件 5 の 5 に従う。
7. If ほかの 15 個の葉か `count` に書き込まれる, the areka shall 値を変えない。

### Requirement 11: 失敗しても先へ進む
**Objective:** As a 利用者, I want 音が鳴らせないときもゴーストが動き続けること, so that 音の装置やファイルの問題で会話が止まらない

#### Acceptance Criteria
1. If ファイルの形式が読めない、または再生の途中で読めなくなる, the areka shall その音を閉じ、ファイルの名前と理由を記録し、台本とほかの音を続ける。
2. If WMA を読む機能が Windows に無い, the areka shall WMA の音だけを失敗として記録し、ほかの形式を鳴らす。
3. While 音の出力の装置が無い, the areka shall 音を時間で進め、音の待ちを、音が鳴る場合と同じ長さで解く。
4. If 音の土台を起こせない, the areka shall 記録し、音のタグでは何もせず、音の待ちでは待たずに、台本を続ける。
5. If 同時に開ける音か鳴らせる単発の上限に達する, the areka shall 土台の決まりのとおりに古い単発を止めるか新しい音を断り、記録する。
6. When `\![sound,cdplay,…]` か、`\![sound,…]` の知らない命令を再生する, the areka shall 何もせずに記録する。
7. The areka shall 音の失敗でメッセージボックスを出さない。
8. When 台本の検査で本書が受ける音のタグを調べる, the areka shall 知らない命令として扱わない。
9. The areka shall 音を鳴らす装置が無くても、時刻を与えて、待ち・停止・一時停止・ファイルが無いとき・出し直し・ゴーストを降ろすときの働きを、同じ結果で繰り返しテストできる。

### Requirement 12: 音のイベントを知らせる
**Objective:** As a ゴーストの作者, I want 音の終わりと失敗を SHIORI で受け取れること, so that 曲が終わったら次の曲をかけるゴーストが動く

#### Acceptance Criteria
1. When 単発が最後まで鳴り終わる, the areka shall 台本を実行したゴーストの SHIORI へ `OnSoundStop` を送り、Reference0 に再生ファイル名、Reference1 に `end` を入れる。
2. When 音がタグ・プロパティ・出し直しの印・ゴーストを降ろすことで止められる, the areka shall `OnSoundStop` を送らない。
3. When ループが最後まで鳴って次の回に入る, the areka shall `OnSoundLoop` を送り、Reference0 に再生ファイル名を入れる。
4. If 音を開けない、または再生の途中で失敗する, the areka shall `OnSoundError` を送り、Reference0 に `play`、Reference1 にエラーコードの数値、Reference2 に再生ファイル名、Reference3 にエラーの文を入れる。
5. If 音のファイルが見つからない, the areka shall 記録だけを残し、`OnSoundError` を送らない。
6. The areka shall 再生ファイル名を、台本に書かれた綴りで入れる。
7. While トークの再生中・パラレルの流れの再生中, the areka shall 音のイベントで音の再生と待ちの時刻を変えない。

## 規模の測り直し

25〜32 タスクと見る（机の上の見積もり）。範囲の外へ出せる物が無いので分けない。設計の後に数え直し、30 タスクになった（内訳は `design.md`）。下の表は設計の前の見積もりである。

| まとまり | タスク |
| --- | --- |
| 3 つのタグの読み取り・命令とオプションの読み取り | 3 |
| 音の一覧（要素名・新しい順・先読み・停止と一時停止）と、土台へのつなぎ・偽の土台 | 5〜6 |
| 受け手・パラレルの流れへの登録・起動・ゴーストを降ろすとき | 3 |
| 音の待ち（遅れて届いた終わりの見分けを含む） | 3〜4 |
| 出し直しの印 | 1〜2 |
| プロパティの読み書き | 2〜3 |
| 曲のタグのつなぎと画像の一時ファイル | 2〜3 |
| 音のイベント | 2〜3 |
| `flele` と待ちの通し番号の小さい拡張 | 2〜3 |
| 台帳・互換の文書・Windows での確かめ | 2 |

## 決めた論点（2026-12-30）

開発者が親のセッションへ「あなたの判断で推奨で良いと考えるなら OK だしてよい」と任せ、親のセッションが全件を推奨案で承認した。

| # | 論点 | 決めたこと | 当たる所 |
| --- | --- | --- | --- |
| 1 | 系統と pasta の取り決め | ループ＝BGM、単発＝効果音。系統とマスターは 100 のまま。系統を指す書き方は足さない。取り決めの版は上げない | 1.11・1.12・3.6・4.6 |
| 2 | 出し直しの印の先頭の判定 | 先に着地した spec が 1 つだけ作る。先頭でない印は効かせず、印 1 つにつき 1 回記録する | 7.4〜7.7 |
| 3 | 音のイベント | 入れる | 要件 12 |
| 4 | `meta.…` の 8 葉 | 読み出しは `flele-music-formats`、プロパティへのつなぎは本書 | 9.8・9.13 |
| 5 | 音の待ちの相手 | そのゴーストの単発の全部。一時停止中の音は数えない | 6.1・6.3・6.6 |
| 6 | `\8` の探す順 | `ghost/master`、最上位のフォルダの順。wave でないファイルも断らない | 2.2 |
| 7 | 同じ要素名の音 | 名前つきの操作は最も新しい 1 つ。単発は重ね、ループは鳴らし直す。`loop` に付いたオプションは無視して記録する | 1.5・1.6・1.8・3.1〜3.3 |
| 8 | 要素名の大小 | 半角の英字の大小を区別しない。`name` は書かれた綴りを返す | 3.6・9.10 |
| 9 | 対象の無い `playing=1` | ファイルを鳴らす | 10.3・10.6 |
| 10 | `@` が先頭より前へ出るとき | 先頭へ移す | 5.4 |
| 11 | `\![sound,preload]` | `load` の別名として受ける。正典のプロパティの節に 2 か所出る | 4.1 |
| 12 | 断った `--eq` | 記録と `error` に残す | 4.8 |
| 13 | SHIORI だけの読み直し | 音を止める（パラレルの流れと同じ） | 8.3 |
| 14 | 音の待ちの間の終了とゴーストの切り替え | 待ちを切ってトークを終わらせる（正典に無い areka の決め）。別れの挨拶の待ちは切らない | 6.9 |

### SSP の実機で測ること

次は仮の答えで、実装の最初のタスクで SSP を測って確かめる。外れたら、設計に書いた「直す所」を直す。

- 音の待ちの相手（6.1・6.3）、`\8` の探す順（2.2）、同じ要素名の単発とループ（1.5・1.6）、`loop` に付いたオプション（1.8）。
- `@` で先頭より前へ出るとき（5.4）、先読みの音の `playing` と `pause`（9.11）、対象の無い `playing=1`（10.3）。
- `OnSoundStop` を、止めた音でも送るか（12.2）。ファイルが無いときの `OnSoundError`（12.5）。再生ファイル名が書いた綴りか、フルパスか（12.6）。
