# 設計の検証: keyframe-definition

- 検証した日: 2026-12-23
- 対象: `design.md`（コミット `6d8a7a8`）
- 判定: **GO**（重大な指摘 2 件は、タスクを作る前に設計の話し合いで決める）

## 要約

設計は `balloon.名前` のブレスと同じ分け方（`areka-parsers` が行を写し、`areka-emo-compose` が値にする）に乗っていて、依存の向きは今の構成と矛盾しない。既存のコードについての記述は、確かめた範囲で実物と一致した。直す必要があるのは、記録が残らない書き方が 1 種類残っていることと、参照の値の数に上限が無いことである。どちらも型か記録の種類を足せば済み、骨組みは変わらない。

## 確かめたこと

ソースを読んで設計の記述と突き合わせた。Rust の組み立てとテストは走らせていない。Windows での結果も無い。

| 設計の記述 | 結果 |
|---|---|
| `is_brace_name`・`lex`・`Token::Brace` が行の番号と原文を捨てる | 一致（`lexer.rs`） |
| `decode_elements` が番号の順に安定して並べ替える | 一致（`decode.rs` 276〜304 行） |
| `animation*.name`・`animation*.keyframe` は記録なしで捨てられ、`saw_modern` も呼ばれない | 一致（`decode_animations`） |
| `may_copy` が真の後に番号ごとに足し、アニメーションは先勝ち | 一致（`fold.rs` の `fold_plain_surface`・`fold_append`・`add_lines`） |
| `ElementKey` と `PathStep::Element` の数え方 | 一致（`plan_static.rs` は描かない行も数える）。土台の絵は層 0 が空のときだけ足されるので、番号はずれない |
| `resolve_digit_images` は行の数と順を変えない | 一致（書き換えるのは `path` だけ） |
| `cycle_classes`・`closes` をクレートの中から呼べる | 一致（`nesting.rs` が `pub(crate)` で再輸出。再帰は使わない） |
| `is_implemented_name` を呼べる | 一致（`method.rs` の `pub fn`） |
| dola の型の公開と `PartialEq` | 一致。`CssEasing` は `FromStr` を持ち、大文字と小文字を区別しない |
| `shell_target.rs` は 992 行で、移す 3 つの関数は約 180 行 | 一致 |
| `expand` の答えが素朴な手順と同じ | Python に写して、循環を含む 20 万個の小さな図で試し、違いは 0 件だった |

## 重大な指摘

### 🔴 指摘 1: 頭が大文字の `keyframe` の行が、記録なしで捨てられる

- **問題**: `own` に入れるのは最初の欄が `keyframe` と完全に一致する行だけである。サーフェスブレスの `Keyframe,呼吸` と `animation10.Keyframe,ゆれ` は、どこにも写されず記録も残らない。`Keyframe.hop1` の見出しは記録するのに、行は記録しないので、扱いが食い違う。また、`is_brace_name` に足すのが小文字の `keyframe.` だけだと、`Keyframe.hop1` と `{` の間にコメントとして扱う行が在るとき、直前の行が見出しに選ばれ、`HeadingNotLowercase` も出ない。
- **影響**: シェルの作者は、動かない理由を記録から見つけられない。`KeyframeBlock` にこの行を運ぶ欄が無いので、実装の途中で気づくと 2 つのクレートの型を直すことになる。
- **提案**: `is_brace_name` は `keyframe.` を大文字と小文字を区別せずに見る。`KeyframeText` に、頭が小文字でない行の列（`Vec<Arc<KeyframeRow>>`）を足し、1 行に 1 件、小文字で書くことを示す `RowNotLowercase` を記録する。`animation*.Name` は要件 14 の 2 に従い、記録しない。
- **要件**: 1.2、1.13、2.10、12.2
- **設計の場所**: 「keyframe_lines」「変えるファイル」の `lexer.rs`、「Error Handling」の記録を足さない所の一覧（この場合が載っていない）

### 🔴 指摘 2: 参照の値の数に上限が無く、1 MB ほどの `surfaces.txt` でメモリを使い切りうる

- **問題**: 参照の行ごとに `Vec<AppliedKeyframe>` を持つので、値の数は（組の数）×（定義の数）になる。設計はこの積を認めたうえで上限を置かない。`AppliedKeyframe` を欄の大きさから約 96 バイトと見積もると、定義 1 万・全部を並べた合成 1 つ・それを指す element の行 1 万で約 9.6 GB になる。この文面は約 1 MB で書ける。
- **影響**: 今の読み込みは、同じ種類の積を `MAX_COPIED_LINES`（1 << 20）で抑えている。この設計だけが上限を持たない。上限を後から足すと、越えたときの記録の種類と文言も要るので、「骨組みは変わらない」では済まない。
- **提案**: 1 つのシェルで持つ `AppliedKeyframe` の合計に、`MAX_COPIED_LINES` と同じ上限を最初から置く。越えた行は参照だけを使わず、`TooManyApplied` を記録し、固有名と変形の中心は残す。解き終えてから数えると 1 行で上限を大きく越えうるので、`expand` に残りの数を渡して途中で打ち切る。
- **要件**: 6.8、12.2、12.3
- **設計の場所**: 「Performance & Scalability」「applied」「table」の `expand`

## 小さな指摘

1. **合成の中の行が 2 件の記録になる**: 「ブレス 1 つを読む手順」の 2 で `UnknownLine`・`RepeatedLine` を記録した行に、3 で `LineInComposite` も付く読み方ができる。→ `keyframe` の行が在るかを先に見て、在れば `LineInComposite` だけにする、と順を書く。
2. **`KeyframeFault` の宣言が無い**: `read_play_options` が返す公開の型なのに、中身は表と文章に分かれている。`UnreadableLine` は代わりの値も文言に載せるが、値を持つ欄が決まっていない。→ `enum` の宣言を欄の型ごと載せる。
3. **`KeyframeFold` の宣言と作り方が無い**: `impl` だけが在り、持つ欄・`new` の引数・`KeyframeText` が空かを誰が見るかが書かれていない。→ `KeyframeReading::fold(&self) -> Option<KeyframeFold<'_>>` のように、空なら `None` を返す口を 1 つ決める。
4. **`fold_shell_with` の引数を増やすと、テストの呼び出し 23 か所を直すことになる**: 5 つのテストのファイルが「変えるファイル」に載っていない。→ 今の 3 引数の `fold_shell_with` を残し、中身を `fold_shell_with_keyframes` に移す。
5. **ブレスの位置が畳み込みの関数に届かない**: `fold_plain_surface`・`fold_append` は `&Surface`・`&SurfaceAppend` だけを受け取り、`BlockRef` を作る番号を持たない。→ 2 つの関数に位置も渡す、と書く。
6. **まとめた 1 件の `surfaces` が決まらない**: 行を読む段の `AppliedTwice`・`OriginOverridden`（`None`）と、割り当てた後の同じ種類（`Some`）を 1 件にするときの値が書かれていない。サーフェス自身の行では、行を読む段の重なりを `finish` の `merge_rows` がもう一度見つける。→ 行を読む段の分が在れば `None` にし、名前は重なりを除いて合わせる、と決める。
7. **間の 0 が 2 通りの値になる**: 書かなければ `IterationDelay::None`、`iteration-delay,0` なら `Fixed(0)` で、`PartialEq` では違う値になる。→ 既定が `None` であることと、`0` をどちらにするかを `number` の節に書く。
8. **`hop` と `swing` を面の表ごとに読み直す読み方ができる**: `EmoWorld::build` は多くのテストとスコープごとの組み直しで呼ばれる。→ 既定の `Arc<ShellKeyframes>` を `LazyLock` で 1 度だけ作る、と書く。
9. **範囲の単位の切り出しが曖昧**: 「残りを単位とする」に従うと、`2s-6s` の単位は `s-6s` になる。→ 単位は続く英字か `%` 1 つまでとし、残りは呼び手が見る、と書く。
10. **指数の足し算の桁あふれ**: `1e99999999999999999999` は指数が整数に収まらない。→ 収まらない指数は `Unreadable` にする、と書く。
11. **「サーフェスの数は掛からない」は、サーフェス自身の参照では成り立たないことがある**: ブレスの列がサーフェスごとに違えば、`merge_rows` の結果もその数だけできる。→ 文を直し、指摘 2 の上限の数にこの分も入れる。

## 良い所

- 行を読む段（1 度だけ）とサーフェスへ割り当てる段を分け、行の番号を身元にした。1 行 1 件の記録・固有名を読んだ順で採ること・`surface0,0` の重なりを、同じ仕組みで満たせる。
- 同じ `fold_shell_with` の走査に差し込むので、先勝ち・追記の条件・行の数の上限を 2 か所で判定しない。`Element` と `Animation` の型も変えずに済む。

## 判定

**GO**。今の構成との食い違いは無く、要件 1〜15 には担当の部品が割り当てられている。重大な指摘 2 件は、欄・記録の種類・上限を足せば直せる。

次にすること:

1. 設計の話し合いで、指摘 1 と 2 を決めて `design.md` に書く。
2. 小さな指摘のうち 1〜6 は、実装する人によって答えが分かれるので、同じときに `design.md` へ書く。
3. `design.md` の「Open Questions / Risks」の 8 件は、仮の答えのままで実装を妨げない。話し合いでまとめて確かめる。
