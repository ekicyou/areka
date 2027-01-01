# Brief: sound-canon-tags

## Problem

- **ゴーストの作者・利用者**: さくらスクリプトの正典には音を鳴らすタグ（`\_v`・`\_V`・`\8`・`\![sound,…]`）があるのに、areka は何も鳴らさない。効果音や BGM を持つゴーストは、黙ったまま動く。
- **開発者**（2026-10-28 `/kiro-discovery`・N3「音の層」）: 「areka に音の層を追加したい。現状、BGM、効果音、声は何も無い」。議題 8 で「正典の音のタグから作り、ノベルの拡張は pasta の依頼書の後に積む」「再生の土台は Media Foundation」「ノベルゲーム基盤の段の先頭」に決めた（原文と決めたことは `doc/ideas/novel-platform.md`）。

## Current State

起票のときの実測（main `d6054e4d`）:

- **鳴らす所が 0**: 音のクレート（rodio・cpal・PlaySound など）は無い。
- **字句だけ**: `\_v`・`\_V` は字句解析で見分けるだけ（`crates/areka-parsers/src/sakura/lexer.rs:291`・`lexer_bare_tag_tests.rs`）。`talk-script-metadata` の brief によれば、解析では `UnknownTag` になる。`\![sound,…]` は汎用の運び手で届くが、受け手が居ない。
- **プロパティは名前だけ**: `currentghost.sound(bgm).pause` など 18 葉を登記してある（`crates/areka-sylphya/src/vocab/dotted.rs`・`dotted_set_ledger_tests.rs`）。値は「音再生基盤」待ちで、登記の持ち主は `property-catalog-lists`（同 brief の 22 行目）。
- **音を待っている spec**: `parallel-visual-script`（v0.4.0・パラレルの台本で音を許すのに鳴らす所が無い・22 行目）と、`sakura-time-directives`（いつか・`\![sound,wait]` を「消費する者が現れるまで」範囲から外している・19 行目と 84 行目）。

正典（ukadoc・2026-10-28 に引き直した）:

- `\_v[ファイル名]`: wave・mp3・wma を再生する。相対パスは「実行したゴーストのフォルダ」/ghost/master から。ファイルが無ければ無視。
- `\_V`: `\_v` の再生が終わるまで待つ。既に終わっているか無ければ無視。
- `\8[ファイル名]`: 自ゴーストのフォルダの wave を再生する。
- `\![sound,play,ファイル名,オプション…]`（`\_v` と同じ・オプションは 2.4〜）・`\![sound,loop,ファイル名]`（`\_V` の対象にならない）・`\![sound,stop,ファイル名]`（省略で全部）・`\![sound,pause,ファイル名]`・`\![sound,resume,ファイル名]`・`\![sound,wait]`（`\_V` と同じ）・`\![sound,load,ファイル名,オプション…]`（先読み・2.4）・`\![sound,option,ファイル名,オプション…]`（再生中のオプションの変更・2.4）・`\![sound,cdplay,トラックNo.]`（音楽 CD）。
- プロパティ（2.8.72）: `currentghost.sound.count`・`currentghost.sound(要素名).{name,loop,playing,pause,position,preload,…}`。`playing`・`pause`・`position` は SET でも効く。プロパティの節は `\![sound,preload]` にも触れる。
- 写しの ukadoc はプロパティの節が古いことがある（2.8.80 で陳腐化）。オプション（`--volume`・`--seektime` など）とプロパティの全部の一覧は、要件の段で ukadoc の本物と照らして決める。

## Desired Outcome

- 正典の音のタグが、SSP と同じ意味で鳴り、止まり、待つ。
- `\_V`・`\![sound,wait]` の待ちが台本の時計（dola）の上で正確に効き、進めたときや中断でも食い違わない。
- 18 葉のプロパティが本物の値を返し、SET の効くものは SET で動く。
- `parallel-visual-script` と `sakura-time-directives` の「鳴らす所が無い」が解ける。
- 音が鳴らない・ファイルが無い・形式が読めないときも、areka は落ちず、記録を 1 行残して先へ進む。
- 後でノベルの音（BGM のクロスフェード・区分ごとの音量・声）を、この上に積める形になっている。

## Approach

- **再生の土台は OS の Media Foundation**（2026-10-28 議題 8 の決定）。正典の wav・mp3・wma をそのまま読め、arm64 でも動き、今使っている `windows` クレートで呼べる＝ライセンスと cargo-deny の心配が無い。効果音を重ねて鳴らす混ぜ方（XAudio2 を併せるか）は設計の段で決める。
- **相対パスは `talk-script-metadata` の関数で解く**（台本を実行したゴーストの `ghost/master` が基準）。`talk-script-metadata`（v0.2.0）はこの spec より先に着地する。
- **音の再生は UI スレッドの外**（読み込みとデコードで描画を止めない）。

## Scope

- **In**: 正典の音のタグ（`\_v`・`\_V`・`\8`・`\![sound,play／loop／stop／pause／resume／wait／load／option…]`）・ukadoc のオプションのうち音にかかわるもの・18 葉のプロパティの値と SET・失敗の記録・決定論のテスト（待ち・止め・一時停止・ファイルが無いとき）。
- **Out**: 音楽 CD（`\![sound,cdplay]`）・動画の再生（`\![sound,play,test.mp4,…]`・pasta も「要るかどうかから決める」）・ノベルの音の拡張（BGM のクロスフェード・同じ曲を鳴らし直さない・区分ごとの音量・台詞と結び付く声・バックログからの聞き直し＝pasta の依頼書の後・roadmap の受け口の節）・音量の設定画面（windows-reactor 待ち）。

## Boundary Candidates

- タグを受けて再生へ渡す所（cue の受け手）。
- 再生の土台（Media Foundation の包み・UI スレッドの外）。
- 待ち（`\_V`・`\![sound,wait]`）と台本の時計（dola）の継ぎ目。
- プロパティの値（sylphya の登記に値を出す）。

## Out of Boundary

- ノベル用の音の命令とその名前（pasta の `novel-areka-contract` が決める）。
- ファイルを指すタグの相対パスの解き方そのもの（`talk-script-metadata`）。
- パラレルの台本の届け方（`parallel-visual-script`）。

## Upstream / Downstream

- **Upstream**: `talk-script-metadata`（v0.2.0・相対パスの基準）・v0.2.0 の dola の時刻の土台（✅ `dola-interrupt-ticks`＝待ちを正確に刻む）。
- **Downstream**: `parallel-visual-script`（音を鳴らす所）・`sakura-time-directives`（`\![sound,wait]`）・ノベルの音の拡張（受け口の節）・`areka-usage-stats` には関係しない。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `property-catalog-lists`（18 葉の登記の持ち主・値はこの spec が出す）・`talk-fast-forward`（進めるときの音の扱い）・`text-reveal-fade`（同じ台本の時計に乗る）。

## Constraints

- 区分 C（ukadoc の拾い残し）・版は新しい段「ノベルゲーム基盤」の先頭（2026-10-28 議題 8）。
- 規模の見立て: M〜L（14〜20 タスク）。Opus。
- ターゲットは x64 と arm64（Media Foundation の両方での動き）。i686 は helper の側の話で、音は本体が鳴らす。
- 時刻は正確に扱う（待ちを丸めない・更新が遅れたら過ぎた分だけ進める）。
- 失敗の経路は記録を残す（`warn!` を 1 行・黙って飛ばさない）。メッセージボックスは出さない。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: ⑴ 進める働きは中身を見ない（開発者）。進めて飛び越えた単発の音も、命令は全部当たる（同時に鳴り始める）。「飛び越えた単発は鳴らさない」は作らない。⑵ 同じ命令（出し直しの印など）を、音の受け口も、ほかの受け口も、同時に拾ってよい（「1 つの命令を拾う係は 1 つまで」の縛りを外す）。⑶ `play` に関わる物は v0.3.0 より後。

## 申し送り（talk-script-metadata より・2026-11-28 着地）

- 台本の付帯情報は `areka_talk::TalkMeta`（`runner: TalkRunner { name, place: Option<GhostPlace { master, root }> }`・`sender: TalkSender`）。受け手は `BootCueSink::begin_talk(talk_id, origin, &TalkMeta)` でトークごとに受け取り、そのトークの最初の合図より前に届く。`GhostSlot` を引かずにこれを覚えて使う（作りの例は `crates/areka-session/src/readme/readme_cue.rs` の `ReadmeCueSink`）。
- 相対パスは `areka_sakura::talk_path::resolve(place, written, SearchOrder)`（在る無しを差し替えてテストするなら `resolve_in`）で解く。`SearchOrder::MasterOnly` は ghost/master だけ、`MasterThenRoot` は ghost/master の次にゴーストの最上位を探す。解けないときは `Unresolved::{Empty, NoPlace, NotFound { last_tried }}`（`reason()` が `empty_path`・`no_place`・`not_found`）で、ログに残してから断る。どちらの探し方を使うかはこの spec の要件の段で決める。

> **pasta の取り決め（取り決めの版 1）からの依頼 04「音」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/04-sound.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 1。出し直しの分だけ 3 の前半）:
> - 足すこと: 音は正典の `\![sound,loop／play／stop,名前]` で受け、独自の鳴らす・止める命令は作らない。区分ごとの音量（曲・効果音・声）は SHIORI が掛け合わせて正典の音量で書くので、areka は区分を持たない。ループの曲の音量は `loop` の後の `\![sound,option,名前,--volume=値]` で決まり、**`loop` の直後の `option` は最初の音から効く**（開く途中に覚えた値を、鳴らし始める前に当てる）。出し直しの印 `\![play,again]` で、鳴っている途中の単発の音と声を止め、曲・環境の音（ループ）は止めない（`play` を待つのはこの 1 つだけ）。進めても既読スキップでも、鳴っている音は時間で進む。
> - 注記: 依頼書の「同じ曲を打ち直さず、止める時は名前を付ける」は SHIORI の側が守る決まりで、areka の要件にはしない。曲のフェード（`\![play,sound,fade,…]`）はこの spec に入れず、`sound-fade-directive` が持つ。

## 2026-12-07 棚卸51の再測定（main 92e740f6）

- **前提の変化**: `talk-script-metadata`・`dola-interrupt-ticks` は着地済み（相対パスは `areka_sakura::talk_path::resolve`・付帯情報は `areka_talk::TalkMeta`）。v0.2.0 の `windows-rs-migration` が `windows` 0.62 をやめて `windows-bindgen` の束縛へ移すので、Approach の「今使っている `windows` クレートで呼べる」は古い＝Media Foundation（と XAudio2）は移行の後の束縛で呼ぶ。音のクレート・Media Foundation の呼び出しは今も 0。
- **触るファイル**: `crates/areka-parsers/src/sakura/{lexer,decode}.rs`（`\_V` は `lexer.rs` の `NO_ARG_TAGS`〔100 行〕・`\_v` の綴りの長さは `bare_tag_len`〔340 行付近〕）・`crates/areka-sakura/src/compile.rs`・`crates/areka-runtime/src/consumer_ledger.rs`（行を足す）と `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`・`crates/areka-sylphya/src/vocab/dotted.rs`（18 葉）と値を出す側・受け口の登録（`crates/areka-session/src/runtime_boot.rs` か `crates/areka-ghost/src/runtime.rs`）・新しい再生の置き場（新しいクレートなら `Cargo.toml`・`Cargo.lock` も）・網羅台帳の行・`doc/compat-architecture.md`。
- **規模**: 20〜26 タスク（pasta の依頼 04 の「`loop` の直後の `option` は最初の音から効く」・`\![play,again]`・進めても時間で進む、を足した見立て）。
- **先に要るもの**: 働きの上では無い（v0.5.0 の先頭）。ただし Media Foundation を呼ぶコードは `windows` の型を新しく使うので、`windows-rs-migration` の着地の後に取る（先に書くと移行で書き直しになる）。
- **優先度の区分**: C（ukadoc の拾い残し＝正典の音のタグ）。
- **要件定義のモデル**: Opus（再生のスレッドは既存の actor の形・待ちは dola の既存の待ちに乗る＝Fable の条件に当たらない）。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**: Current State の「`lexer.rs:291`」は古い（上の 100 行・340 行付近）。Approach の `windows` クレートの文（上）。Approach と Upstream の「`talk-script-metadata` はこの spec より先に着地する」は済んだ。`consumer_ledger.rs` に行を足す `sakura-raise-directive`・`backlog-canon-store`、`decode.rs` を分け合う `backlog-canon-store`、`dotted.rs` を分け合う `currentghost-property-tree`（v0.3.0）とは同じウェーブに置かない。
- **v0.2.0 の間の割り込み**: 不可（Media Foundation の呼び出しは `windows` の型を新しく使う＝移行の対象が増える・新しいクレートなら `Cargo.toml`／`Cargo.lock` にも触る）。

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

## 2026-12-19 申し送り: 再生の土台は flele

`/kiro-discovery` で、サウンドのサブシステム `flele`（新しいクレート・XAudio2）を起票した。この spec はその上に積む。

- **再生の土台**: Approach の「再生の土台は OS の Media Foundation」は `flele` に置き換わる。デコードは `flele` が持つ（wav・Ogg Vorbis・FLAC・MP3 は symphonia で読む。WMA は Media Foundation で読む。`flele-wma-decode` で着地済み）。この spec は、正典のタグとプロパティを `flele` の口へつなぐ。
- **系統**: `flele` は BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ。正典のタグをどの系統に入れるか（たとえば `loop` は BGM、`play` は効果音）と、系統を指す書き方は、この spec の要件の段で決める。依頼 04 の「区分ごとの音量は SHIORI が掛け合わせるので、areka は区分を持たない」と食い違うので、取り決めの版の扱いを要件の段の最初に pasta のセッションへ相談する。系統の音量が 100 のままなら、SHIORI が掛け合わせた `--volume` は今と同じに聞こえる。
- **オプション**: `--balance`・`--rate`・`--seektime`・一時停止・再開は `flele` の口で受ける。`--eq` は `flele-spatial-effects` が器を作る。`--spectrum` と `OnSoundSpectrum` は範囲の外（ロードマップの覚え書き「音」）。
- **待ち**: `\_V`・`\![sound,wait]` の待ちは、`flele` が出す声の終わりの時刻（dola の時刻）で解く。外の完了を待つ区切りは dola に在る（`crates/dola/src/cue/command.rs` の `BarrierKind::WaitForRelease`・`CuePlayer::resolve_release` で解く・先例は `--event=` つきの同期の `\![move]`）。これを使うかは設計の段で決める。`talk-linked-voice` も同じ継ぎ目を使う。
- **規模**: 土台が抜けるので小さくなる。要件の段で測り直す。
- **areka との接続**: `flele` は公開クレートを目指し、areka を知らない（`areka-actor` にも依存しない）。areka の側の接続（合図の受け手・actor で包むか・bevy の World への届け方・相対パス）は、この spec が持つ。

## 申し送り（flele-spatial-effects より・2026-12-26）

- **`--eq` の受け口**: `Mixer::set_equalizer(id, 列)` と、鳴らす前の `PlayRequest::effects.equalizer`。列は低い帯域からの dB で、0・5・10・15・31 個だけを受ける。0 個は全部 0 dB と同じ。ほかの個数は `Error::InvalidEffect`、数でない値は `Error::InvalidValue` で断り、今の EQ を変えない。±24 dB の外は端の値に収めて記録を残す。
- **プリアンプ**: `Mixer::set_preamp(id, dB)`（±24 dB）。EQ を渡していない音にも効く。
- **引き継ぎ**: 同じファイルを新しく鳴らしても、前の音の EQ とプリアンプは引き継がない。
- **論点**: 断られた `--eq` をゴーストへどう伝えるか（記録だけか）を、この spec の要件の段で決める。
- 参照: `.kiro/specs/completed/flele-spatial-effects/design.md` と `crates/flele/README.md` の「Effects」。

## 申し送り（flele-wma-decode より）

- **変わった事実**: `flele` は WMA を読む。長さは「分からない」（状態の `length` は `None`）として扱い、ループのタグは読まない。Windows に読む機能が無い（N エディションなど）ときは、WMA だけが「形式を読めない」の失敗になる。
- **見直しが要る論点**: 長さの分からない形式（WMA と、長さの無い MP3 など）では、シークと始まりの位置の失敗がすべて「範囲の外」で返る。ファイルの読み取りが失敗したときも同じで、本当の理由は記録にだけ出る（`crates/flele/src/stream/` の `BlockMaker::seek` と `serve`）。タグの側で 2 つを見分ける必要があるなら、公開の `Error` に種類を足すかを決める。
- **参照先**: `.kiro/specs/completed/flele-wma-decode/design.md` の「WmaReader」と「Error Handling」。

## 申し送り（flele-music-formats より・2027-01-01 着地）

- **曲のタグの口が在る**: `flele::read_tags(path) -> Result<Tags, OpenError>`。条件つきのタスク 12.1 と 12.2 の条件は満たされた。鳴らせない形式は断る。wav と WMA では、いつもタグが無い。
- **読める形式が増えた**: AAC-LC（M4A と ADTS）・Apple Lossless（M4A）・AIFF。ADTS の長さは「分からない」になる。
- **記録に出る警告**: symphonia は、M4A を開くたびに `WARN skipped 4 bytes of junk at 0` を記録する。M4A はシークの前に開き直すので、ループのたびにも 1 行増える。音には影響しない。
- **見直しが要る論点**: areka が flele を使い始めると、この警告が areka の記録に出る。symphonia の警告を areka の側で落とすか、そのまま残すかを、この spec で決める。落とすなら、壊れた音のファイルを調べるときに要る警告まで消えないかも見る。
- **参照先**: `.kiro/specs/completed/flele-music-formats/design.md` の「`sound-canon-tags` との約束」と、`crates/flele/README.md`。
