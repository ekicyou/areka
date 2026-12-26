# Design Document: balloon-inline-image

## Overview
**Purpose**: ゴーストの作者が `\_b[ファイルパス,inline]` で書いた画像を、バルーンの台詞の中に 1 文字として置く。後ろの文字は画像の次から続き、折り返し・追記・リンクの範囲の中でも崩れない。

**Users**: 台詞に小さな絵やバナーを入れるゴーストの作者と、その台詞を読む利用者が使う。

**Impact**: 今は「知らないタグ」として捨てている `\_b[…,inline…]` を、専用の命令・合図・文字の項目として通す。画像の無い台本は、合図も並びも画素も変わらない。座標の形 `\_b[…,x,y]` は今の道に残す。

この文書のコードの行と関数は、2026-12-23 の作業ブランチで読んで確かめた。Windows でしか動かない物（ビルド・テスト・DirectWrite・WIC・SSP）は**どれも確かめていない**。確かめていない点は「実装で最初に測ること」と「Risks」に並べる。

### Goals
- `inline` の 3 つの形と、`opaque`・`use_self_alpha`・`--clipping`・`--scaling`、相対パス・絶対パス・base64 を読む。
- 読むのが遅い画像では台本の始まりだけを遅らせ、始まった後の間隔を変えない（7.11・7.12）。
- 画像の無い台本の見た目と動きを変えない（3.13）。

### Non-Goals
- 座標の形・exe/dll のリソース（`balloon-image-layer` が受け持つ）。
- 動く画像を動かすこと・URL・プラグインのフォルダ・環境変数・`--source`。
- `\__q` の範囲の実装（`range-choice-tag` が受け持つ）。

## Boundary Commitments

### This Spec Owns
- `\_b[…,inline…]` の引数の読み方と、その答えを使う 3 か所（組み立て・`check_script`・画像の読み込み）の一致。
- 画像の合図の運搬名 `\_b` と引数の形。
- 台本 1 つ分の画像の読み込み（場所の確かめ・上限・透過・切り抜き）と、出せない画像の記録。
- 再生の起点を刻む前に受け手の支度を待つ口（`CueSink::prepare`・`CueSink::is_ready`）。
- 文字の項目 `TextItem::Image` と、その並び・描画・帯・つなぎ目での扱い。

### Out of Boundary
- `TextItem` のほかの種類の並べ方（`text-typesetting`・`text-ruby`）。この spec は、足すときの決まりだけを書く。
- 行の中の印（`\![*]`・`%*`）の見た目と並び。コードを共有する所でも結果を変えない。
- シェルの element定義の読み方と描き方。`ElementOptions` の答えを変えない。
- 台本を制限する表（`script_restriction.rs`）。`\_b` は表に載せない（正典が制限していないため）。使うのは外部扱いの区分だけ。

### Allowed Dependencies
- `areka_sakura::talk_path`・`TalkMeta`・`ScriptOrigin::is_external_treated`。
- `areka-emo-atlas` の `ElementDecoder`・`Normalizer`・`UseSelfAlpha`、`areka-emo-present` の `MarkerImage`、`areka-parsers` の `ElementOptions`。
- 新しい外部クレートは足さない。`Cargo.toml` の依存は変えない。
- `areka-emo-text` から `areka-ghost`・`areka-emo-atlas` への依存は足さない。

### Revalidation Triggers
- `TextItem::Image` の形、または「序数を取る項目」の決まりが変わる → `text-typesetting`・`text-ruby`・`range-choice-tag`。
- `CueSink::prepare`・`is_ready` の約束が変わる → 受け手を包む型（`ScopeGate`・`StrictTap`）と再生の駆動。
- 運搬名 `\_b` の引数の形が変わる → 文字の層・seriko・画像の読み込み。
- `InlineImageTag` の読み方が変わる → `balloon-image-layer`（オプションの読みを使い回すとき）。

## Architecture

### Existing Architecture Analysis
- 台本は `areka-parsers`（読み）→ `areka-sakura`（組み立てと再生）→ 受け手の列、の順に流れる。トークのスレッドが全部の受け手へ同じ合図を配る。
- 文字の層は、UI のスレッドで届いた順に列（`HeldQueue`）へ持ち、フレームの頭で時刻の来た物を当てる。純粋層はファイルを読まない。
- 印 `\![*]` が「1 文字分の枠に絵を重ねる」道を通している。画像は幅と高さが文字と違うので、項目を分ける。
- 相対パスは `talk_path::resolve` が解く。受け手は `begin_talk` で実行者の置き場と出どころを受け取る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers[areka-parsers]
        TagReader[InlineImageTag]
    end
    subgraph Sakura[areka-sakura]
        Compile[compile]
        Drive[drive Armed]
    end
    subgraph Runtime[areka-runtime]
        Gate[ScopeGate]
        ImgSink[InlineImageSink]
        Loader[inline image load]
    end
    subgraph Atlas[areka-emo-atlas]
        Bytes[decode bytes]
    end
    subgraph EmoText[areka-emo-text]
        State[TextItem Image]
        Layout[layout and bands]
        Draw[line drawing]
    end
    TagReader --> Compile
    Compile --> Drive
    Drive --> Gate
    Gate --> ImgSink
    ImgSink --> Loader
    TagReader --> Loader
    Loader --> Bytes
    ImgSink --> State
    State --> Layout
    Layout --> Draw
```

**Architecture Integration**:
- 型: 受け手の包み（`ScopeGate` と同じ形）で画像の読み込みを差し込む。再生の駆動は「支度が済んだか」を聞くだけで、画像を知らない。
- 依存の向き: `areka-parsers` → `dola` → `areka-sakura` → `areka-emo-atlas`・`areka-emo-present` → `areka-emo-text` → `areka-runtime` → `areka-session` → `areka`。左の crate は右の crate を引かない（`areka-parsers` と `dola` は互いに独立）。
- 新しい部品: 引数の読み手（3 か所の答えをそろえる）、受け手の包みと読み込み（UI もトークのスレッドも止めない）、描画の 1 ファイル（印の道と分ける）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 台本の読み | `areka-parsers`（既存） | タグ・オプション・base64 を読む | base64 は自前で読む。依存は足さない |
| 再生 | `dola` 0.3.0・`areka-sakura` | 起点の前の支度を待つ | `CueSink` に既定の中身つきの口を 2 つ足す。既存の実装は書き換えずに通る |
| 画像 | WIC・`image` 0.25.10（既存） | メモリの中の画像を読む | WIC の束縛に `CreateStream`・`IWICStream::InitializeFromMemory`・`CreateDecoderFromStream` を足す |
| 描画 | DirectWrite・Direct2D（`HIGH_QUALITY_CUBIC` の定数だけ束縛を足す） | 画像の幅だけ文字をずらし、絵を重ねる | `IDWriteTextLayout1::SetCharacterSpacing` は束縛済み |

## 主な決定

研究ログ（`research.md` §7）の 15 項目への答え。比べた案と理由の詳細は `research.md` §10 に置く。

| # | 項目 | 決定 | 理由 |
|---|---|---|---|
| 1 | 合図の運び方 | 命令は `Instruction::InlineImage { args }`、合図は `Custom` の運搬名 `\_b` | `\f` と同じ組み合わせ。命令を専用にすると `check_script` の漏れをコンパイラが止める。`CueCommand` は crates.io に公開済みで、種類を足すと外の利用者が壊れる |
| 2 | 読む時とスレッド | `Start` を受けた時に**別のスレッド**で読み始める。トークは `Armed` のまま待ち、済んだ後の最初の `Tick` で起点を刻む。置き場は `ScopeGate` の内側の `InlineImageSink` | 下の「読み込みと起点」 |
| 3 | 項目の形 | `TextItem::Image { image }`。1 項目＝1 序数 | 下の「TextItem::Image と、項目を足す spec の決まり」 |
| 4 | 描き方 | 画像の位置に 1 画素の全角空白を置き、`SetCharacterSpacing` で画像の幅へ広げ、絵を上に重ねる。横書きで文字を下げる量は**行の値**（`PositionedLine::images`）に持つ | 印・フェード・動きの道を使い回せる。下げる量を使う所が 5 か所あり、描く段で毎回求めると食い違う |
| 5 | 行の高さと文字の大きさ | 画像のある行だけ、行の高さとは別に文字の大きさを持つ。帯は文字の大きさから決め、画像を含む区間だけ画像の矩形まで広げる | 画像の無い行は今の式のまま 1 画素も変わらない |
| 6 | 引数を読む関数 | `areka-parsers` の `sakura::InlineImageTag`。`read_options` は crate の外へ出さない | 同じ crate の中なら崩れの列をそのまま読める |
| 7 | 素材の色空間 | `AssetColorSpace::Srgb` に固定 | `areka.colorspace` はシェルとバルーンの絵の宣言で、`ghost/master` の画像には宣言が無い（4.6 と同じ考え） |
| 8 | 拡大縮小 | 画素は元の大きさで持ち、描くときに伸ばす。どちらかの軸を縮めるときは `HIGH_QUALITY_CUBIC`、ほかは線形 | 対応表 §8 の「画素を CPU で拡大しない」と「縮めるときの平均」に従う。1 画素を 4096 四方へ広げる指定でもメモリが増えない |
| 9 | 絵の覚えと読み直し | D2D の絵は描き手ごとの一覧に持ち、今の行に無い絵を描画の終わりに捨てる。同じ画像は 1 つの台本で 1 度だけ読む | 1 枚だけの覚えでは 2 枚の画像で毎回作り直す |
| 10 | strict の点 | `InlineImageIgnored`・`InlineImageUnreadable`。1 つのタグに各 1 件まで、この順に出す | 10.2・10.3 の 2 種類に 1 対 1 で当たる |
| 11 | 記録 | イベント `inline_image_unavailable`・`inline_image_option_ignored`。欄は「Monitoring」 | |
| 12 | 溜まった `Tick` | 溜まらない。トークのスレッドは待つ間も `Tick` を受け取って捨てる | 2 の結果 |
| 13 | 引用符の無い base64・exe/dll | `args[1]` が `inline` にならないので、今の座標の形と同じ道に残る | 1.7・10.5 |
| 14 | base64 | `areka-parsers` に自前の小さな読み手を置く | 下の「base64 の読み手」 |
| 15 | 上限の確かめ | 見出しを読んだ所で呼び手に可否を聞き、断られたら画素を確保しない（`decode_bytes` の `admit`） | 見出しだけを読む口と読む口を分けると、同じファイルを 2 度開く |

### 読み込みと起点

**今の動き**（`areka-sakura/src/drive.rs`）: `on_start` が組み立てて `Armed` になり、最初の `Tick(t)` で `t` を起点に刻み、受け手を登録し（`origin_set` → `preview`）、同じ `t` で最初の合図を配る。`Tick` は 50 ミリ秒ごとに届く（`areka-ghost/src/ticker.rs`）。

**採らない案**:
- `preview` の中で読む: 起点を刻んだ後なので、読んだ時間の分の合図がまとめて届く（7.12 を破る）。
- `on_start` の中で読む: 読む間に `Tick` が受け箱に溜まり、最初に取り出す `Tick` の時刻が古い。その時刻が起点になり、結局まとめて出る。さらに、配送係は古いトークを閉じるときスレッドの終わりを待つ（`close_active_if_any` の `join`）。読み込みで固まると、そのゴーストの配送係が止まる。

**採る案**: トークのスレッドは読まない。
1. `on_start` は、組み立てた台本の合図を全部の受け手の `prepare` へ渡す。`InlineImageSink` は画像の合図があれば読み込みのスレッドを 1 つ起こす。
2. `Armed` で `Tick` を受けたら、全部の受け手の `is_ready` を聞く。1 つでも偽なら、その `Tick` を捨てて `Armed` のまま待つ。
3. 全部が真になった `Tick` の時刻を起点にする。この `Tick` は受け取った直後の物なので、時刻は古くない。

この形で次の 5 点が決まる。
- **7.12**: 起点が後ろへずれるだけで、合図の間隔は変わらない。遅れは「読み終えるまで」＋次の `Tick` まで（50 ミリ秒以内）。
- **中断と置き換え**: 待つ間もトークのスレッドは受け箱を回すので、`Close` に直ちに応じ、今の `Armed` の腕がそのまま `TalkDone{Interrupted}` を返す。受け手が落ちると読み込みへ取りやめの旗が立ち、読み込みのスレッドは今の 1 枚で終わる。結果は受け手がいないので捨てられる。
- **9.8**: UI のスレッドも、配送係も、トークのスレッドも読み込みを待たない。トークのスレッドはトークごと、配送係はゴーストごとに 1 つで、読み込みのスレッドもトークごとに使うので、別のゴーストを待たせない。1 つの台本が動かす複数のキャラクターは、台詞の始まりだけが一緒に遅れ、絵の動きは止まらない。
- **画像の無い台本**: `is_ready` は既定で真なので、今と同じ `Tick` で始まる。
- **前の台詞**: 新しい台本の全消し（または `\C`）は起点の後に届くので、読む間は前の台詞が見えたままになる。追記の「始まり」は `\C` の合図の時刻なので、待つ間に現れた前の台詞の画像も残る（7.6）。

**待つ時間の上限は置かない**。応答しないネットワークのフォルダでは OS の失敗が返るまで始まらないが、次のトークや中断は通る。

### 画像と合図の順

`InlineImageSink::preview` は、読み終えた画像の束を文字の層へ送ってから、内側の `preview` を呼ぶ。同じ送り口なので、届く順は「前のトークの終わり → 画像の束 → 先渡し → 最初の合図（全消しか `\C`）」になる。前のトークの終わりが先に並ぶのは、配送係が古いトークのスレッドを合流してから新しいトークを起こすため。

文字の層では、画像の束を先渡しと同じ「時刻を持たない物」として列に入れる。前のトークの合図がまだ列に残っていれば、束はその後ろで待つ。先渡しの空回しと、`\C` を当てた後のやり直し（`rehearse_again`）は、どちらも束を当てた後の状態の写しから始まるので、同じ画像を引ける。

### ネットワークのパスの確かめ

外部から届いた扱い（`ScriptOrigin::is_external_treated()`）の台本では、書かれたパスを**字面だけ**で判定し、`talk_path::resolve` より前に断る。`resolve` は `Path::exists` を呼び、それだけで相手の機械へ接続するため。

判定の関数は `is_remote_path(written) -> bool`。`/` と `\` を同じ区切りとみなし、次の順に見る。

| 書き方 | 答え |
|---|---|
| 区切り 2 つで始まるパスの全部（`\\server\share\…`・`//server/share/…`・`\/server/…`・`\\?\UNC\…`・`\\.\UNC\…`・`\\?\GLOBALROOT\…`・`\\?\C:\…`・`\\.\C:\..\UNC\…`） | 真 |
| `\??\` で始まるパス | 真 |
| ほか（`C:\…`・`images\a.png`・`..\a.png`・`\a.png`） | 偽 |

`\\?\C:\…` のような手元のドライブの長い書き方も断る。`\\.\C:\..\UNC\server\share\a.png` が正規化で相手の機械を指しうるため（Windows では確かめていない）で、外部の台本は `C:\…` と書けば足りる。相対パスは、`ghost/master` そのものがネットワークのフォルダにあっても断らない（利用者がそこから起動しており、台本が新しい接続先を選べない）。割り当てたドライブ（`Z:\`）も同じ理由で手元のドライブと同じに読む。ゴースト自身の台本はこの判定を通さない（2.13）。

### base64 の読み手

自前の小さな読み手を `areka-parsers` に置く。
- `base64` クレートを直接の依存にすると「1 ウェーブに 1 本だけの席」と `THIRD-PARTY-NOTICES.md` の更新が要る。得る物は 1 つの関数だけ。
- Windows の `CryptStringToBinaryW` は、束縛とライブラリの追加が要り、`check_script` と同じ純粋な関数にならない。Linux でも確かめられない。

決まり: 標準の 64 文字だけを受け、空白・タブ・改行は読み飛ばし、末尾の `=` は省いてもよい。ほかの字・余りの桁（4 で割って 1 余る）・空のデータは「読めない」。`data:image/` と `;base64,` は大文字と小文字を区別しない。`data:` で始まってこの形でない物も「base64 として読めない」に入れる。形式の語は読まない（2.9）。

## TextItem::Image と、項目を足す spec の決まり

`text-typesetting`・`text-ruby` にはまだ設計が無い。先に `main` へ入った決めに後の 2 本が従う約束なので、この節がその決めになる。

### 新しい項目の形

```rust
pub enum TextItem {
    // 既存: Glyph { text } / LineBreak { ratio } / CursorMove { x, y } / Seam { tail }
    /// 文中の画像 1 つ（グリフ序数を 1 つ取る・折り返しの塊をここで終わらせる）。
    Image { image: Arc<InlineImage> },
}

impl TextItem {
    /// グリフ序数を 1 つ取る項目か（`Glyph` と `Image`）。
    pub fn takes_ordinal(&self) -> bool;
}
```

- `InlineImage` の `PartialEq`・`Eq` は手で書き、画素は `Arc::ptr_eq` で比べる。毎フレームの行の鍵の比べで画素を読まない（`derive` の `Eq` では、別の `Arc` が同じ画像を持つときに全部の画素を比べる）。空回しと本番は同じ束を引くので、`Arc` は同じになる。`Debug` は手で書き、大きさだけを出す。
- 項目が持つのは**読み終えた値**だけ。読み込みの途中の状態は入れない。空回しと本番で項目が等しくないと、先読みが「食い違う」と判断するため。
- 出せない画像は項目を作らない（9.1）。

### 序数の決まり

序数を取る項目を足すときは、`apply_cue` の中で次の 3 つを同じ数だけ進める。

1. `items` へ項目を 1 つ。
2. `reveal.extend_chunk(1, fire_time, duration, …)` で現れる時刻を 1 つ。
3. `push_current_style(…, 1, …)` で装飾の番号を 1 つ。

開いているアンカーは `extend_open_anchor_range(1)` で範囲だけを伸ばす（題に足さない・8.3）。

### `\C` のつなぎ目での切れ方

`start_append` は、追記の時刻までに現れた序数の数 `keep` を求め、`keep` 番目の序数の項目から後ろを捨てる。

| 場面 | 結果 | 要件 |
|---|---|---|
| 画像がちょうどその時刻までに現れている | 項目は丸ごと残る（`visible(at)` は `<=`） | 7.6 |
| まだ現れていない | 項目は丸ごと消える。時刻と装飾の番号も同じ数だけ消える | 7.7 |
| 残った最後の項目が画像 | `Seam` を置かない。画像が塊を終わらせているので、追記の字と前の字がつながらない | 7.9 |
| 残った最後の項目が字で、次が画像だった | `Seam { tail: [] }` を置く。残りの字を集める `rest_of_run` は画像で止まる | 7.9 |
| 切った字の後ろに画像があった | `tail` は画像の手前の字まで。画像は `tail` に入らない | 7.8・7.9 |

1 項目＝1 序数なので、画像の一部だけが残ることは無い（7.8）。

追記で切ったリンクの題は `trim_spans` が組み直す。題は序数の範囲で切るので、画像は空の文字列として 1 つ数える。数えないと、`\_b[a.png,inline]\_a[OnX]あいう\_a` を「い」の後で切ったとき、題が「あい」でなく「い」になる（8.3）。

### 後の spec が従う決まり

1. **序数を数える所と、序数の範囲で飛ばす・切る所は `takes_ordinal` を通す**。`matches!(…, TextItem::Glyph { .. })` で数えない。数え漏れはコンパイラが教えないため。
2. **`TextItem` の `match` に `_ =>` を書かない**。種類を足したときにコンパイルが止まる所を増やす。
3. 種類を足す spec は、設計に次の 4 つを書く: 取る序数の数・折り返しの塊を終わらせるか・`\C` で切れる単位・`Seam` の `tail` に入るか。
4. **塊を終わらせる項目**（`Image` と同じ組）は `tail` に入れず、残った最後の項目になったときは `Seam` を置かない。
5. **塊の中に入る項目**（字と同じ組）は `tail` に入る。`tail` の要素の型 `(Arc<str>, StyleId)` で足りなければ、`tail` の型を広げる spec が `rest_of_run`・`segment.rs`・`segment_advance_sum` の 3 か所をそろえて直す。
6. **序数を 2 つ以上取る項目**（振り仮名の親文字など）を作る spec は、切る位置が項目の中に落ちたときの切り方を自分で決め、`start_append` に腕を足す。この spec の「丸ごと残すか消すか」は 1 序数の項目だけの決まりである。
7. 項目の値は、空回しと本番で等しくなる物だけにする。

## File Structure Plan

行数は 2026-12-23 の値。上限は 1 ファイル 1,000 行（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。

### 新しいファイル
```
crates/
├── areka-parsers/src/sakura/
│   ├── inline_image.rs               # InlineImageTag: 引数の読み・切り抜きと大きさの計算・崩れの列・記録用の短縮
│   ├── inline_image_tests.rs
│   ├── base64.rs                     # base64 の読み手（純粋）
│   └── base64_tests.rs
├── areka-sakura/src/
│   ├── compile_inline_image_tests.rs # 合図の時刻・記録・strict の点
│   └── drive_prepare_tests.rs        # 支度を待つ間の Tick・Close・起点
├── areka-emo-atlas/src/decode/
│   └── wic_arm_bytes_tests.rs        # メモリからの読み（形式・1 枚目・admit の拒否）
├── areka-runtime/src/
│   ├── inline_image_sink.rs          # InlineImageSink: 文字の受け手の包み
│   ├── inline_image_sink_tests.rs
│   ├── inline_image_load.rs          # 台本 1 つ分の読み込み・ネットワークの確かめ・上限・記録・スレッド
│   └── inline_image_load_tests.rs
├── areka-emo-text/
│   ├── src/
│   │   ├── inline_image.rs           # InlineImage・InlineImages・鍵・合図の見分け・行の中の矩形（純粋）
│   │   ├── inline_image_tests.rs
│   │   ├── state_inline_image.rs     # 合図の適用（state の子・純粋）
│   │   ├── state_inline_image_tests.rs      # 項目・時刻・アンカー・\C の切れ方・空回しとの一致
│   │   ├── segment_inline_image_tests.rs    # 塊の終わり（segment_plan と BreakMemo の一致）
│   │   ├── layout_inline_image_tests.rs     # 送り・行の高さ・折り返し・スクロール・縦書き
│   │   ├── choice_image_band.rs      # 画像を含む区間の帯（choice の子・純粋）
│   │   ├── choice_image_band_tests.rs
│   │   ├── viewbox_draw_inline_image.rs     # 画像の幅を空ける範囲指定・D2D の絵の一覧・画像の塗り
│   │   ├── viewbox_draw_inline_image_tests.rs
│   │   └── actor_inline_image_tests.rs      # 束の受け取りの順・捨てる時・箱
│   └── tests/inline_image_readback_test.rs  # WARP の読み戻し（透過・切り抜き・拡大縮小・帯・フェード）
└── areka/src/runtime_tests/
    └── inline_image_script_tests.rs  # 台本から文字の層までの通し・追記・別のゴーストの置き場
```

`areka-emo-text/src/lib.rs` の一覧への登録（emo-text の「1 本だけの席」を使う）:

| 一覧 | 足すファイル |
|---|---|
| `PURE_SOURCES`（数の検査を 122 → **130**） | `inline_image.rs`・`inline_image_tests.rs`・`state_inline_image.rs`・`state_inline_image_tests.rs`・`segment_inline_image_tests.rs`・`layout_inline_image_tests.rs`・`choice_image_band.rs`・`choice_image_band_tests.rs` |
| `SOURCES_OUTSIDE_THE_PURE_SCAN` | `viewbox_draw_inline_image.rs`・`viewbox_draw_inline_image_tests.rs`・`actor_inline_image_tests.rs` |
| `DRAW_FACADE_SOURCES` | なし（名前が `draw` で始まるファイルを足さない） |

先に別の spec が数を変えていたら、その時点の数に 8 を足す。

### Modified Files

**読みと再生**
- `areka-parsers/src/sakura/model.rs`（189）— `Instruction::InlineImage { args }` と運搬名 `INLINE_IMAGE_TAG_CARRIER`。
- `areka-parsers/src/sakura/decode.rs`（494）— `_b` の腕。`args[1]` が `inline`（大小無視）のときだけ新しい命令、ほかは今の `decode_passthrough_tag`。
- `areka-parsers/src/sakura/mod.rs`・`areka-parsers/src/shell/mod.rs` — 公開と、`element_options` を `pub(crate) mod` にする 1 語。
- `dola/src/cue/sink.rs` — `CueSink::prepare`・`is_ready`（既定の中身つき）。
- `areka-sakura/src/compile.rs`（667）— 画像の腕、`surface_follows` の「時間を使う命令」に 1 つ追加。
- `areka-sakura/src/drive.rs`（794）— `on_start` の終わりの `prepare`、`Armed` の `Tick` の頭の `is_ready`。
- `areka-sakura/src/strict.rs`（250）— 点を 2 つ（`ALL` は 16 → 18）と文面 1 つ。
- `areka-seriko/src/looper_trigger.rs` — 画像の合図で `push_mark`（印と同じ 1 字分）。
- `areka/src/mcp/check_script_judge.rs`（155）— 画像の腕。

**画像の読み込み**
- `areka-emo-atlas/src/decode.rs`（612）— `ElementDecoder::decode_bytes`（既定は「読めない」）と `MemoryDecoder` の答え（中身のバイト列を鍵に登録し、上限のテスト用に大きさだけの登録も受ける）。
- `areka-emo-atlas/src/decode/wic_arm.rs`・`image_arm.rs` — メモリから読む道。`image_arm` の開く関数を読み手の型で一般にする。
- `crates/tool-bindings/src/areka-emo-atlas.txt` と、作り直す `areka-emo-atlas/src/bindings.rs`。
- `areka-runtime/src/scope_cue.rs`（198）— `ScopeGate` に `prepare`（上限を越えるスコープを除く）・`is_ready` の受け渡し。
- `areka-runtime/src/consumer_ledger.rs`（462）・`consumer_ledger_test_support.rs` — 運搬名 `\_b` の行（担当は `TextLayer`）と見本。
- `areka-runtime/src/lib.rs` — モジュールの宣言。
- `areka-session/src/runtime_boot.rs` — `ScopeGate::new(text)` を `ScopeGate::new(InlineImageSink::new(text))` に替える。
- `areka/src/runtime_tests/zorder_wiring_tests.rs:50` — 受け手の並びを字で見張る文を合わせる。

**文字の層**
- `sink.rs`（569）— `TextMsg::InlineImages` と `EmoTextSink::deliver_images`。`handle_text_msg_with` では、先渡しと同じ印の道（`on_talk_mark`）へ流し、`receive_msg` の腕に足す。
- `actor_held.rs` — `Held::InlineImages`（時刻を持たない）。`release_talk` で状態の束を空にする。
- `state.rs`（797）— `TextItem::Image`・`takes_ordinal`・束の欄・適用の腕（中身は子のファイル）。
- `state_append.rs`（144）— `end_of_glyphs`・`rest_of_run`・`Seam` を置く条件・`trim_spans` の題の組み立て（序数で飛ばして切るので、画像を空の文字列として数える。`_ => None` はやめる）。
- `lookahead.rs` — 空回しの「字を足した」の判定。
- `segment.rs`（748）— `segment_plan` と `BreakMemo::plan` の腕。
- `layout.rs`（629）— `PositionedGlyph::image`・`PositionedLine::images`。
- `layout_scan.rs`（532）・`layout_scan_glyph.rs`（199）・`layout_styled.rs`（178）・`layout_line_ops.rs` — 画像の腕、`following_glyph_height`（項目を見る 2 か所の両方。`_ =>` はやめる）、行の高さと文字の大きさの追跡、インク。
- `canvas.rs`（614）— 行の値と画像を住人へ写す。`ImageSeam` は触らない（座標の形のために残す）。
- `choice.rs`（791）— 区間を画像の境で分ける・区間ごとの帯。計算は `choice_image_band.rs`。
- `actor_present.rs`（962・余裕 38）— `choice_ranges` から帯の計算を 1 回呼ぶだけ。
- `draw_line_store.rs`（274）— 行の覚えの鍵に画像の大きさの列を足す。
- `viewbox_draw_decoration.rs` — 画像の字を独立した区間にし、下線の区間から外す。
- `viewbox_draw_render.rs`（756）・`viewbox_draw_record.rs`（496）・`viewbox_draw_fade.rs`（749）・`viewbox_draw.rs`（430）— 下の「行の描画」の呼び出しだけ。
- `viewbox_diff.rs` — 行の範囲を文字の領域で切る口。
- `marker_surface.rs` — `marker_bitmap` の中の「画素の列から D2D の絵を作る」所を、始まりの位置と行の幅を受ける関数に分ける。

- `crates/tool-bindings/src/areka-emo-text.txt` と、作り直す `areka-emo-text/src/bindings.rs` — `D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC`。

**触らない**: `look.rs`（983）・`viewbox_draw_glyphs.rs`（941）。

**記録（実装の終わり・11.1〜11.4）**: `doc/ukadoc-coverage/ledger/sakura-script.toml`・`doc/compat-architecture.md` §8・`doc/ssp-mcp/areka-tools.md`。

## System Flows

### 台本の始まりから最初の合図まで

```mermaid
sequenceDiagram
    participant D as Dispatcher
    participant T as Talk thread
    participant S as InlineImageSink
    participant L as Load thread
    participant U as Text layer
    D->>S: begin_talk place and origin
    D->>T: Start
    T->>S: prepare cues
    S->>L: start job
    D->>T: Tick t1
    T->>S: is_ready
    S-->>T: false
    Note over T: t1 is dropped and Armed is kept
    L-->>S: images
    D->>T: Tick t2
    T->>S: is_ready
    S-->>T: true
    Note over T: origin is t2
    T->>S: preview
    S->>U: InlineImages
    S->>U: Upcoming
    T->>S: emit first cue
    S->>U: Cue
```

読む間に `Close` が届いたら、トークは `Armed` の今の腕で終わる。`S` が落ちて取りやめの旗が立ち、`L` の結果は届かない。

### 画像 1 つの判定の順

```mermaid
flowchart TD
    A[書かれた欄] --> B{空か}
    B -->|はい| X[出せない]
    B -->|いいえ| C{扱わない指し方か}
    C -->|はい| X
    C -->|いいえ| D{data で始まるか}
    D -->|はい| E[base64 を読む]
    D -->|いいえ| F{外部扱いでネットワークのパスか}
    F -->|はい| X
    F -->|いいえ| G[talk_path で解いて読む]
    E --> H[見出しの大きさと合計]
    G --> H
    E -->|読めない| X
    G -->|無い| X
    H -->|上限を越える| X
    H --> I[画素を読む]
    I -->|読めない| X
    I --> J[透過]
    J --> K{切り抜きが空か}
    K -->|はい| X
    K -->|いいえ| L[出せる]
```

ファイルに触るのは `G` が初めてで、`F` はその前にある（2.12）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 画像を 1 つ置く | decode・compile・InlineImageCue | `Instruction::InlineImage` | 始まり |
| 1.2 | `opaque` の形 | InlineImageTag | `InlineImageAlpha::Opaque` | |
| 1.3 | オプションを順によらず当てる | InlineImageTag | `read` | |
| 1.4 | `opaque` と `--option=opaque` | InlineImageTag | `read` | |
| 1.5 | 大文字と小文字を区別しない | decode・InlineImageTag | `read` | |
| 1.6 | 続けて書いた数だけ並べる | compile・InlineImageCue | 合図 1 つ＝項目 1 つ | |
| 1.7 | 座標の形は変えない | decode | `decode_passthrough_tag` | |
| 2.1 | `ghost/master` を基準に探す | InlineImageLoad | `talk_path::resolve_in(MasterOnly)` | 判定の順 |
| 2.2 | ほかのフォルダを探さない | InlineImageLoad | `SearchOrder::MasterOnly` | |
| 2.3 | `..` を許す | InlineImageLoad | `resolve` は字面を制限しない | |
| 2.4 | 絶対パス | InlineImageLoad | `resolve` | |
| 2.5 | 台本を実行したゴーストから探す | InlineImageSink | `begin_talk` の `TalkMeta` | |
| 2.6 | 読める形式 | BytesDecoder | `decode_bytes` | |
| 2.7 | 動く画像は 1 枚目 | BytesDecoder | `decode_bytes` | |
| 2.8 | base64 の画像 | InlineImageTag・InlineImageLoad | `InlineImageSource::Data` | 判定の順 |
| 2.9 | 形式は中身で見分ける | BytesDecoder | 先頭の署名 | |
| 2.10 | 置き場が無くても base64 は出す | InlineImageLoad | `Data` は `place` を読まない | |
| 2.11 | 大きさと合計の上限 | InlineImageLoad・BytesDecoder | `admit` | 判定の順 |
| 2.12 | 外部扱いはネットワークを読まない | InlineImageLoad | `is_remote_path` | 判定の順 |
| 2.13 | ゴースト自身は読む | InlineImageLoad | `LoadJob::external` が偽 | |
| 3.1 | 直前の文字の次に置く | InlineImageLayout | `Scan::glyph` | |
| 3.2 | 送り＝幅（縦書きは高さ） | InlineImageLayout | `InlineImage::advance` | |
| 3.3 | バルーンと同じ拡大率 | InlineImagePaint | `scale(k)` の変換 | |
| 3.4 | 横書きは下端をそろえる | InlineImageLayout・InlineImagePaint | `LineImages::text_drop`・`rect_in_line` | |
| 3.5 | 行の高さ | InlineImageLayout | `LineHeights` | |
| 3.6 | 縦書きは中心をそろえる | InlineImageLayout・InlineImagePaint | `rect_in_line` | |
| 3.7 | 画像の前で折り返す | InlineImageLayout | 計画に無い項目の 1 字ずつの規則 | |
| 3.8 | 行より広い画像 | InlineImageLayout・LineRange | 行頭の 1 つの例外 | |
| 3.9 | 前後で折り返せる | SegmentBreak | `segment_plan`・`BreakMemo` | |
| 3.10 | スクロール | InlineImageLayout | `visible_window_scaled`（変えない） | |
| 3.11 | シェルの中のバルーン | InlineImageCue・InlineImageLayout | 場所の鍵ごとの同じ道 | |
| 3.12 | 範囲より高い画像 | InlineImageLayout・LineRange | 最新行への飽和 | |
| 3.13 | 画像の無い台詞は変えない | InlineImageLayout ほか全部 | `images` が `None` の行は今の式 | |
| 4.1 | 指定なしの透過 | InlineImageLoad | `UseSelfAlpha::Undeclared` | |
| 4.2 | `use_self_alpha` | InlineImageLoad | `UseSelfAlpha::On` | |
| 4.3 | `opaque` | InlineImageLoad | `UseSelfAlpha::Full` | |
| 4.4 | 両方 | InlineImageTag | `Opaque` が勝つ | |
| 4.5 | 抜き色は元の左上 | InlineImageLoad | 透過 → 切り抜きの順 | 判定の順 |
| 4.6 | descript の指定を当てない | InlineImageLoad | タグの値だけを渡す | |
| 5.1 | 矩形を切り抜く | InlineImageTag・InlineImagePaint | `crop` | |
| 5.2 | 左上を含み右下を含まない | InlineImageTag | `crop` | |
| 5.3 | 重なる部分だけ | InlineImageTag | `crop` | |
| 5.4 | 空の矩形は出さない | InlineImageTag・InlineImageLoad | `crop` が `None` | 判定の順 |
| 5.5 | 値の不足 | InlineImageTag・compile | `ClipTooFew` | |
| 5.6 | 数でない値は 0 | InlineImageTag・compile | `ClipNotInteger` | |
| 5.7 | 重複は最後の 1 つ | InlineImageTag・compile | `ClipRepeated` | |
| 6.1 | `横 縦` | InlineImageTag | `placed_size` | |
| 6.2 | `サイズ 基準辺` | InlineImageTag | `placed_size` | |
| 6.3 | 切り抜いてから拡大縮小 | InlineImageLoad | `crop` → `placed_size` | |
| 6.4 | 負の数の反転 | InlineImageTag・InlineImagePaint | `flip` | |
| 6.5 | 片方だけ 0 | InlineImageTag | `placed_size` | |
| 6.6 | 1〜4096 画素 | InlineImageTag | `placed_size` | |
| 6.7 | 読めない値 | InlineImageTag・compile | `ScalingUnreadable` | |
| 6.8 | element定義と同じ扱い | InlineImageTag | `ElementOptions::scaled_size` | |
| 7.1 | 1 文字分の時間 | compile・seriko | `CHAR_NOMINAL_MS` | |
| 7.2 | 前の文字より先に出さない | InlineImageCue | `RevealSchedule` | |
| 7.3 | 現れた文字を動かさない | InlineImageSink・InlineImageLayout | 読み終えてから起点を刻む | 始まり |
| 7.4 | 現れ方を当てる | InlineImagePaint | `MarkerPaint::Picture` | |
| 7.5 | 文字と一緒に消える | InlineImageCue | `clear_content`（変えない） | |
| 7.6 | 現れた画像は残る | InlineImageCue | `start_append` | つなぎ目の表 |
| 7.7 | 現れていない画像は消える | InlineImageCue | `start_append` | つなぎ目の表 |
| 7.8 | 2 つに切らない | InlineImageCue | 1 項目＝1 序数 | つなぎ目の表 |
| 7.9 | 折り返しを保つ | InlineImageCue・SegmentBreak | `rest_of_run`・`Seam` の条件 | つなぎ目の表 |
| 7.10 | 追記の画像の置き場 | InlineImageSink | 束はトークごと・項目は自分の `Arc` | |
| 7.11 | 始まりだけ待つ | PrepareGate | `is_ready` | 始まり |
| 7.12 | 間隔を変えない | PrepareGate | 起点＝済んだ後の `Tick` | 始まり |
| 8.1 | 画像の矩形を押せる | ImageBand | `image_bands` | |
| 8.2 | 画像だけの範囲 | ImageBand・InlineImageCue | `extend_open_anchor_range` | |
| 8.3 | 引数に混ぜない | InlineImageCue | `trim_spans`・`extend_open_anchor_range` | |
| 8.4 | 帯は画像の後ろ | ImageBand・InlineImagePaint | 塗る順（帯 → 文字 → 下線 → 絵） | |
| 8.5 | 同じ行の選択肢 | ImageBand | 文字の大きさの帯＋`text_drop` | |
| 8.6 | `\__q` の範囲 | ImageBand | 範囲の種類を見ない | |
| 8.7 | 飾りを当てない | InlineImagePaint | 画像の区間を下線・打ち消し線から外す | |
| 9.1 | 詰めて記録する | InlineImageLoad・InlineImageCue | `inline_image_unavailable` | 判定の順 |
| 9.2 | トークを止めない | InlineImageLoad・PrepareGate | 失敗は束に無いだけ | |
| 9.3 | 扱わないオプション | InlineImageTag・compile | `inline_image_option_ignored` | |
| 9.4 | 扱わない指し方 | InlineImageTag・InlineImageLoad | `UnsupportedSource` | 判定の順 |
| 9.5 | 効果の無いオプション | InlineImageTag | 崩れにしない | |
| 9.6 | 記録は 1 度 | InlineImageLoad・compile | どちらもトークに 1 回 | |
| 9.7 | 256 文字まで | InlineImageTag | `log_head` | |
| 9.8 | 動きと操作を止めない | InlineImageLoad・PrepareGate | 読み込みのスレッド | 始まり |
| 10.1 | 知らないタグと言わない | decode | 印を付けない | |
| 10.2 | 「無視した」 | StrictPoints | `InlineImageIgnored` | |
| 10.3 | 「読めない引数」 | StrictPoints | `InlineImageUnreadable` | |
| 10.4 | ファイルを見ない | StrictPoints | `InlineImageTag` だけを読む | |
| 10.5 | 座標の形の答え | decode | `ReadNote::UnknownTag` のまま | |
| 10.6 | `dump_balloon` に写る | InlineImagePaint | 文字の面に描く（道具は変えない） | |
| 11.1 | 台帳の `inline` の 3 行 | 記録の作業 | | |
| 11.2 | 座標の 3 行は残す | 記録の作業 | | |
| 11.3 | 対応表 §8 | 記録の作業 | | |
| 11.4 | `check_script` の説明 | 記録の作業 | | |
| 12.1 | 並びと見た目のテスト | Testing Strategy | | |
| 12.2 | 追記のテスト | Testing Strategy | | |
| 12.3 | 透過・上限・遅れのテスト | Testing Strategy | | |
| 12.4 | SSP の測り | 実装で最初に測ること | | |
| 12.5 | 実機の確かめ | Testing Strategy | | |

## Components and Interfaces

部品とファイルの対応: InlineImageTag＝`sakura/inline_image.rs`・`sakura/base64.rs`／compile の腕と StrictPoints＝`compile.rs`・`strict.rs`・`check_script_judge.rs`／PrepareGate＝`dola/src/cue/sink.rs`・`drive.rs`・`scope_cue.rs`／BytesDecoder＝`decode.rs`・`wic_arm.rs`・`image_arm.rs`／InlineImageLoad＝`inline_image_load.rs`／InlineImageSink＝`inline_image_sink.rs`／InlineImageCue＝`inline_image.rs`・`state_inline_image.rs`・`state_append.rs`／SegmentBreak＝`segment.rs`／InlineImageLayout＝`layout*.rs`／ImageBand＝`choice.rs`・`choice_image_band.rs`／InlineImagePaint＝`viewbox_draw_inline_image.rs`／LineRange＝`viewbox_diff.rs`。

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| InlineImageTag | areka-parsers | 引数を読む唯一の関数 | 1.2〜1.5, 2.8, 4.4, 5, 6, 9.3〜9.5, 9.7 | ElementOptions (P0) | Service |
| compile の腕・StrictPoints | areka-sakura・areka | 合図を作り、崩れを知らせる | 1.1, 1.6, 5.5〜5.7, 6.7, 7.1, 9.3, 10 | InlineImageTag (P0) | Event |
| PrepareGate | dola・areka-sakura | 支度を待ってから起点を刻む | 7.11, 7.12, 9.2, 9.8 | CueSink (P0) | Service, State |
| BytesDecoder | areka-emo-atlas | メモリの中の画像を読む | 2.6, 2.7, 2.9, 2.11 | WIC (P0)・image (P0) | Service |
| InlineImageLoad | areka-runtime | 台本 1 つ分を読む | 2, 4, 5.4, 6.3, 9 | BytesDecoder (P0)・talk_path (P0) | Batch |
| InlineImageSink | areka-runtime | 文字の受け手の包み | 2.5, 7.3, 7.10 | EmoTextSink (P0) | Service |
| InlineImageCue | areka-emo-text 純粋 | 合図から項目を作る | 1.1, 1.6, 7, 8.3, 9.1 | state (P0) | State |
| SegmentBreak・InlineImageLayout | areka-emo-text 純粋 | 折り返しと並び | 3, 7.9 | layout (P0) | Service |
| ImageBand | areka-emo-text 純粋 | 帯と押せる場所 | 8.1〜8.6 | choice (P0) | Service |
| InlineImagePaint・LineRange | areka-emo-text COM | 画像と文字を描く | 3.3, 3.4, 3.8, 3.12, 5.1, 6.4, 7.4, 8.4, 8.7, 10.6 | DirectWrite (P0)・D2D (P0) | Service |

### 台本の読みと再生

#### InlineImageTag

| Field | Detail |
|---|---|
| Intent | `\_b[…,inline…]` の引数を読む唯一の純粋な関数 |
| Requirements | 1.2, 1.3, 1.4, 1.5, 2.8, 4.4, 5.1〜5.7, 6.1〜6.8, 9.3, 9.4, 9.5, 9.7 |

```rust
pub struct InlineImageTag<'a> {
    pub source: InlineImageSource<'a>,
    pub alpha: InlineImageAlpha,
    pub faults: Vec<InlineImageFault<'a>>,
    // 切り抜きと拡大縮小は非公開の ElementOptions で持つ
}

pub enum InlineImageSource<'a> {
    Empty,
    /// `environment` は `%名前%` の形を含むか（在るファイルならそのまま読む）。
    File { written: &'a str, environment: bool },
    /// `data:` で始まる欄（`;base64,` の後ろ。形が崩れていれば `None`）。
    Data { payload: Option<&'a str>, written: &'a str },
    Unsupported { written: &'a str, kind: UnsupportedSource },
}
pub enum UnsupportedSource { Url, ExecutableResource }
pub enum InlineImageAlpha { Undeclared, SelfAlpha, Opaque }
pub enum InlineImageFault<'a> {
    UnsupportedOption { name: &'a str, value: &'a str },
    ClipTooFew { value: &'a str },
    ClipNotInteger { value: &'a str },
    ClipRepeated,
    ScalingUnreadable { value: &'a str },
    ScalingRepeated,
}
pub struct PixelRect { pub left: u32, pub top: u32, pub right: u32, pub bottom: u32 }

impl<'a> InlineImageTag<'a> {
    pub fn read(args: &[&'a str]) -> InlineImageTag<'a>;
    /// 元の画像の大きさから、使う矩形。空なら `None`。
    pub fn crop(&self, original: (u32, u32)) -> Option<PixelRect>;
    /// 切り抜いた後の大きさから、並べる大きさと（左右, 上下）の反転。
    pub fn placed_size(&self, cropped: (u32, u32)) -> ((u32, u32), (bool, bool));
}
pub fn decode_base64(text: &str) -> Option<Vec<u8>>;
/// 記録に書く先頭の 256 文字（char の数で切る）。
pub fn log_head(text: &str) -> &str;
```

- 事前条件: `args[1]` は `inline`（読み手が確かめ済み）。`args[0]` が欄、`args[2..]` がオプション。
- 事後条件: 全部の入力に答えを返す（失敗しない・panic しない・記録を出さない）。
- `--clipping=100 30 150 90` は、値を空白で割って `--clipping,100,30,150,90` に組み直し、`ElementOptions` へ渡す。`--scaling` も同じ。渡すのはこの 2 つだけなので、`--alpha` は `UnsupportedOption` になる。
- 扱わない指し方: `英字://` で始まる物が `Url`、最後のカンマの前が `.exe`・`.dll`（大小無視）で終わる物が `ExecutableResource`。カンマの無い `a.exe` はふつうのファイル名として読み、読み込みの段で「画像として読めない」になる。
- `--option=fixed`・`background`・`foreground` は崩れにしない。空のオプションの欄は読み飛ばす。

#### compile の腕と StrictPoints

| Field | Detail |
|---|---|
| Intent | 画像の合図を 1 文字分の長さで作り、崩れを記録と strict へ出す |
| Requirements | 1.1, 1.6, 5.5, 5.6, 5.7, 6.7, 7.1, 9.3, 9.6, 10.1〜10.5 |

**Event Contract**
- 合図: `CueCommand::command_carrier(INLINE_IMAGE_TAG_CARRIER, args)`。`args` は台本の引数そのまま。長さは `CHAR_NOMINAL_MS`、`offset` を同じだけ進める。
- 組み立ては**オプションの崩れだけ**を `warn!` に残す。画像を出せない理由は読み込みの側だけが残すので、同じ事を 2 度書かない。

| 点 | 種類 | 出す条件 | 文面 |
|---|---|---|---|
| `InlineImageIgnored` | `ignored` | `UnsupportedOption` が在る・`Unsupported`・`File { environment: true }` | 今の `MSG_IGNORED` |
| `InlineImageUnreadable` | `unreadable_argument` | base64 が読めない・`ClipTooFew`・`ClipNotInteger`・`ScalingUnreadable` | `an argument of this inline image is unreadable; playback ignores it or leaves the image out` |

- 点を決める関数 `strict::inline_image_points(args) -> Vec<DetectionPoint>` を、組み立てと `check_script` の両方が呼ぶ。
- `ClipRepeated`・`ScalingRepeated` は記録だけに残し、点にしない（10.2・10.3 に無い）。

#### PrepareGate（`CueSink` の 2 つの口と `Armed`）

| Field | Detail |
|---|---|
| Intent | 受け手の支度が済んでから起点を刻む |
| Requirements | 7.11, 7.12, 9.2, 9.8 |

```rust
pub trait CueSink {
    // 既存の口は変えない
    /// 起点を刻む前に 1 度、再生の側が台本の合図の全部（隔たりのまま）を渡す。時間の掛かる支度は
    /// ここで始め、待たずに戻る。既定は何もしない。
    fn prepare(&mut self, cues: &[Cue]) { let _ = cues; }
    /// 支度が済んだか。偽の間、再生の側は起点を刻まず、合図も先渡しも配らない。
    /// 待たずに答える。一度真を返したら真のまま。既定は真。
    fn is_ready(&mut self) -> bool { true }
}
```

**State Management**
- `TalkPhase` の種類は増やさない。`Armed` の意味を「起点を待つ」から「起点か支度を待つ」に広げる。
- `prepare` は、空でない台本が `Armed` になる直前に、全部の受け手へ登録順に 1 度呼ぶ。空の台本では呼ばない。
- `Armed` で `Tick` を受けたら、全部の受け手の `is_ready` を聞く。1 つでも偽なら `Armed` を書き戻す。strict の覆い（`StrictTap`）は起点の後に掛けるので、変えない。
- `Close`・`KeepChoiceWait`・`ResolveChoice`・`ReleaseWait` の `Armed` の腕は変えない。
- 不変条件: `is_ready` が偽の間、受け手には `prepare` より後の知らせが届かない（`KeepChoiceWait` の `choice_wait_kept` は除く。今も起点の前に届く）。

### 画像の読み込み

#### BytesDecoder

| Field | Detail |
|---|---|
| Intent | メモリの中の画像から、1 枚目の画素を読む |
| Requirements | 2.6, 2.7, 2.9, 2.11 |

```rust
pub enum BytesError {
    /// 呼び手が大きさを断った（画素は確保していない）。
    Refused,
    /// 画像として読めない。
    Unreadable { source: String },
}
pub trait ElementDecoder {
    /// メモリの中の画像の 1 枚目を、乗算済み BGRA で読む。`admit(幅, 高さ)` は見出しを読んだ後、
    /// 画素を確保する前にちょうど 1 度呼ぶ。偽なら `Refused`。既定は `Unreadable`。
    fn decode_bytes(
        &self,
        bytes: &Arc<[u8]>,
        admit: &mut dyn FnMut(u32, u32) -> bool,
    ) -> Result<DecodedImage, BytesError>;
}
```

- 順: 動く画像（APNG・動く WebP）の見分け → その 1 枚目／WebP の静止画／WIC の 1 枚目。`decode` と `probe_animation` の今の決まりと同じ答えにする。
- ファイルも base64 もこの 1 本を通す（ファイルは呼び手がメモリへ読む）。見出しを確かめた物と画素を読む物が必ず同じになる。
- WIC のストリームは元のメモリを借りるだけなので、`bytes` は変換器を落とすまで生かす（`// SAFETY:` に書く）。

#### InlineImageLoad

| Field | Detail |
|---|---|
| Intent | 台本 1 つ分の画像を読み、出せない理由を 1 度だけ記録する |
| Requirements | 2.1〜2.13, 4.1〜4.6, 5.4, 6.3, 9.1, 9.2, 9.4, 9.6, 9.7, 9.8 |

**Batch / Job Contract**
- Trigger: `InlineImageSink::prepare` が画像の合図を 1 つ以上見つけた時。
- Input:

```rust
pub(crate) struct LoadJob {
    /// 画像の合図の引数（同じ引数は 1 つにまとめ、台本の順を保つ）。
    pub requests: Vec<Vec<String>>,
    pub place: Option<GhostPlace>,
    /// 外部から届いた扱いの台本か。
    pub external: bool,
    pub ghost: String,
    pub cancel: Arc<AtomicBool>,
}
/// 判定と読みの本体（スレッドも COM も持たない・テストはここを呼ぶ）。
pub(crate) fn load_images(
    job: &LoadJob,
    decoder: &dyn ElementDecoder,
    files: &dyn ImageFiles,
) -> InlineImages;
/// 在る無し（`talk_path::resolve_in` へ渡す）とファイルの読み（本番は std::fs・テストは呼ばれた回数も数える）。
pub(crate) trait ImageFiles {
    fn exists(&self, path: &Path) -> bool;
    fn read(&self, path: &Path, limit: u64) -> std::io::Result<Vec<u8>>;
}
/// 読み込みのスレッドを起こし、結果の口を返す。
pub(crate) fn spawn_load(job: LoadJob) -> Receiver<InlineImages>;
```

- Validation: 「画像 1 つの判定の順」のとおり。合計は 2 つを別々に、台本の順に足す。⑴ 元の画素数（同じファイルか base64 で、同じ透過の指定なら 1 度だけ）⑵ 切り抜いた後の画素数（さらに同じ矩形なら 1 度だけ）。⑵ は D2D の絵の一覧の鍵と同じ数え方なので、GPU のメモリの上限になる。断った画像はどちらにも足さない。
- 上限: 1 辺 4,096・合計は ⑴⑵ とも 64,000,000 画素。加えて、ファイルの大きさは 256 MiB までにする（それより大きいファイルをメモリへ読まない）。
- Output: 出せた画像だけの束。無い画像の理由は記録に残っている。
- スレッド: プロセスに 1 つの `ActorCarriers` の上で回す（トークと同じく、画像のある台本のたびに OS のスレッドを起こさない）。本体の頭で `CoInitializeEx`（MTA）を呼び、成功したときだけ終わりに対で解く（`switch_assets.rs` の `spawn_build_worker` と同じ形）。`WicDecoderArm::new` が失敗したら、全部の画像を理由 `decoder_unavailable` で「出せない」にする。
- 取りやめ: 画像と画像の間で旗を見る。
- 画素の持ち方: 透過を当てた元の画像を `Arc<MarkerImage>` で 1 つ持ち、切り抜きは矩形だけを持つ。1 枚の大きな画像を何度も切り抜いてもメモリが増えない。

#### InlineImageSink

| Field | Detail |
|---|---|
| Intent | 文字の受け手を包み、画像の束を先渡しより先に届ける |
| Requirements | 2.5, 7.3, 7.10 |

- `BootCueSink` を自分で実装する（`Clone` を持たない）。`clone_box` は、内側の `EmoTextSink` の複製と空の状態を持つ。
- `begin_talk`: 置き場・ゴーストの名・外部扱いかを覚える。
- `prepare`: `Custom` の運搬名が `\_b` の合図を集める。無ければ「済み」。在れば読み込みを始める。
- `is_ready`: 結果の口を待たずに見る。口が切れていれば（読み込みのスレッドが落ちた）`error!` を 1 行残し、空の束で「済み」にする。台本は止まらない。
- `preview`: 束があれば `EmoTextSink::deliver_images` を呼んでから内側の `preview` を呼ぶ。
- ほかの口は内側へそのまま渡す。落ちるときに取りやめの旗を立てる。
- 読み込みの始め方は、構築のときに関数で受ける（本番は `spawn_load`）。テストは結果を渡す時を自分で決める。

### 文字の層（純粋）

#### InlineImageCue

| Field | Detail |
|---|---|
| Intent | 画像の束を持ち、合図から `TextItem::Image` を作る |
| Requirements | 1.1, 1.6, 7.2, 7.5〜7.9, 8.2, 8.3, 9.1 |

```rust
/// 並べる画像 1 つ（画素は元の大きさ・`crop` の部分を `size` の大きさで描く）。
pub struct InlineImage {
    pub pixels: Arc<MarkerImage>,
    pub crop: PixelRect,
    pub size: (u32, u32),
    pub flip: (bool, bool),
}
impl InlineImage {
    /// 行の向きに取る長さ（横書き＝幅・縦書き＝高さ）。
    pub fn advance(&self, mode: WritingMode) -> f32;
    /// 行の積み重なる向きの長さ（横書き＝高さ・縦書き＝幅）。
    pub fn extent(&self, mode: WritingMode) -> f32;
}
/// 台本 1 つ分の画像（鍵は合図の引数）。複製は参照の数だけが増える。
pub struct InlineImages(/* Arc<BTreeMap<InlineImageKey, Arc<InlineImage>>> */);
impl InlineImages { pub fn get(&self, args: &[&str]) -> Option<&Arc<InlineImage>>; }
/// 行の矩形の左上から見た、画像の矩形。そろえ方を決める唯一の関数。
pub fn rect_in_line(line_extent: f32, inline_pos: f32, image: &InlineImage, mode: WritingMode) -> CellRect;
```

- 束は `TextLayerState` の欄に持つ。空回しの写しも同じ束を引く。
- 束に無い合図は、項目も序数も足さない。後ろの文字の時刻は合図の発火時刻で決まるので、1 文字分の間だけが残る。
- 束は次の束で入れ替わり、トークの終わりで空になる。画面に出ている画像は項目が自分の `Arc` で持つので消えない。
- 鍵を引数そのものにするので、同じ画像を何度書いても 1 つを使い回し、組み立ての側で番号を振らなくてよい。

#### SegmentBreak と InlineImageLayout

| Field | Detail |
|---|---|
| Intent | 画像で塊を終わらせ、画像の大きさで送りと行の高さを決める |
| Requirements | 3.1, 3.2, 3.4〜3.13, 7.9 |

```rust
pub struct PositionedGlyph {
    // 既存の欄: text / inline_pos / advance / style
    /// 画像なら `Some`（`text` は全角の空白）。
    pub image: Option<Arc<InlineImage>>,
}
pub struct PositionedLine {
    // 既存の欄: rect / glyphs / ink_overhang / ink_top_inset
    /// 画像のある行だけ `Some`。
    pub images: Option<LineImages>,
}
pub struct LineImages {
    /// 行の文字の最大の大きさ（文字が無ければ `None`）。
    pub text_em: Option<f32>,
    /// 横書きで、行の上端から文字の枠の上端までの量（縦書きと、文字の方が高い行は 0）。
    pub text_drop: f32,
}
```

- 塊: `segment_plan` と `BreakMemo::plan` は画像で run を閉じ、次の run を画像の次の序数から始める。画像の序数はどの塊にも入らない。
- 配置: 画像は字と同じ関数（`Scan::glyph` の後半）を通す。渡すのは送り・行の高さへの寄与・画像の参照だけ。計画に無い序数は今の「1 字ずつの規則」になり、行の残りに収まらなければ前で折り返し、行頭なら範囲を越えても置く（3.7・3.8）。`\_l` の直後の例外も同じ所で決まる。
- 行の高さ: `LineHeights` が、行全体の最大（文字と画像）と文字だけの最大を別々に追う。文字の無い行では、画像の位置の装飾の番号が指す文字の大きさを、行の高さの下限にする（低いアイコンの後に文字が現れても、アイコンが下がらない）。行送りは行全体の最大から今の式で出す。
- `text_drop` は、画像のある行でだけ「行の高さ − `text_em`」を入れる。行矩形の引き算で求めない（画像の無い行に丸めの差を持ち込まないため）。
- 後ろの字の大きさを先に見る `following_glyph_height` は、画像なら画像の `extent` を返す。
- インク: 画像の字は字のインクに数えず、序数だけを進める。文字のインクは `text_drop` だけ下げる。上端の余白は、文字のインクの上端と一番高い画像の上端の、上にある方で決める。

#### ImageBand

| Field | Detail |
|---|---|
| Intent | 画像を含む行の帯と押せる場所を決める |
| Requirements | 8.1, 8.2, 8.4, 8.5, 8.6 |

- `line_bands` は、画像のある行では `text_em` を文字の大きさとして今の式で帯を求め、横書きは `text_drop`、縦書きは「（列の幅 − `text_em`）の半分」を寄せに足す。同じ行の選択肢の帯は文字の高さのままになる（8.5）。
- `annotate_lines` は、範囲の 1 行分を「文字の部分」と「画像の部分」に分け、`LineChoiceSegment` に画像かどうかの印を付ける。画像の無い行の出力は変わらない。
- 新しい関数 `image_bands(lines, segments, bands, mode)` は、画像の部分の帯を「行の文字の帯 ∪ 画像の矩形」にして区間の欄 `band: Option<LineBand>` に入れる。文字の無い行では画像の矩形だけ。`derive_hit_rows` と `decorate_canvas` は、区間の帯があればそれを、無ければ行の帯を使う。塗る所と押せる所が同じ値から出る今の形を保つ。
- 1 つの範囲が 1 行で複数の区間になるが、折り返した範囲も今すでに複数の区間になるので、選択肢の数え方は変わらない。

### 文字の層（描画）

#### InlineImagePaint と LineRange

| Field | Detail |
|---|---|
| Intent | 画像の幅だけ文字をずらして 1 行を組み、画像を重ねる |
| Requirements | 3.3, 3.4, 3.6, 3.8, 3.12, 5.1, 6.4, 7.4, 8.4, 8.7, 10.6 |

- **行の TextLayout**: 画像の位置は全角の空白 1 つ。その範囲に、文字の大きさ 1 画素と、後ろ側の字間「送り − 1」を指定する。空白が 1 画素なので字間は負にならず、行の基線も周りの文字だけで決まる。横書きの箱の高さは `text_em`（画像だけの行で `None` のときは既定の文字の大きさ）、縦書きは列の幅（今の列のレシピのまま、文字が列の中心に来る）。
- **既定の見た目の行**: 画像のある行は、装飾が無くても `line_layout_for` の早い戻り（`default_only`）を通さず、範囲の指定を必ず当てる。
- **描き始め**: 横書きは原点を `text_drop` だけ下げる。下線は原点から集めるので一緒に下がる。原点 (0, 0) の下線を使う `pull_window` には同じ量を足す。はみ出しの上側からは `text_drop` を引く（負なら 0）。
- **行の覚え**: `LineLayoutStore` の鍵に、画像の（幅, 高さ）の列を足す。
- **飾り**: 画像の字は独立した区間にし、下線の区間に入れない。打ち消し線は、文字の範囲指定の後に画像の範囲だけを偽にする（8.7）。
- **絵**: `MarkerPaint` に `Picture { 矩形, 絵, 反転, 補間 }` と `Skipped`（絵を作れなかった）を足す。`viewbox_draw_record.rs` と `viewbox_draw_fade.rs` の `has_image` は `Picture` も数える（数えないと、範囲によらない記録とみなされ、LineRange の前提が崩れる）。フェードと動きは、印と同じく「行の中の順」で字の集まりに結び付くので、作れない絵も 1 つ分を占める。印と画像を拾う条件は 1 つの関数にし、`marker_paints` と `marker_groups` が同じ物を使う。
- **置き場所**: 矩形は `rect_in_line` が決める。左上は拡大率を掛けた後の画素の境に丸める（縦書きの中心そろえで半画素ずれてぼけるのを防ぐ）。大きさは丸めない。
- **D2D の絵**: 切り抜いた矩形の左上から始まる画素の列を、元の画像の行の幅のまま `CreateBitmap` へ渡す。CPU の写しも、切り抜きの外の画素のにじみも無い。色空間の直しは `marker_bitmap` と同じ。
- **絵の一覧**: 描き手が（画像の `Arc`・切り抜き → 絵）の一覧を持つ。作れなかった事も覚え、記録を繰り返さない。行の同期の終わりに、今の行に無い物を捨てる。消去・追記・装置の作り直しは、行が無くなるか描き手ごと捨てられるので、別の処理は要らない。
- **LineRange**: 行の絵は行の範囲の大きさで焼くので、4096 四方の画像が 1 枚あると、見えない所まで焼いて GPU のメモリを使う。画像のある行の範囲が文字の領域より大きいときは、範囲を今の送りの位置で見える所まで縮める。行の記録は範囲が変わると取り直される（画像のある行は今も `range_independent` が偽）。
- **塗る順**は今のまま（帯 → 文字 → 下線 → 絵）。透けた所から帯が見え、画像の色は変わらない（8.4）。

#### 要約だけの部品
- **seriko**: `observe_talk_cue` は運搬名 `\_b` で `push_mark` を呼ぶ。出せない画像でも、次の文字の時刻は合図の頭が下限になるので、文字の層と同じ時刻になる。
- **dump_balloon**: 文字の面の写しを使うので変えない。シェルの中のバルーンの文字は、今もこの道具の絵に入らない。
- **表示の判断**: 見えている序数の数で決まるので、画像だけの台詞ではバルーンが出て、出せない画像だけの台詞では出ない（9.1）。

## Error Handling

### Error Strategy
画像 1 つの失敗はその画像だけに閉じ、台本は続ける。失敗は「束に無い」という 1 つの形で文字の層へ伝わり、文字の層は理由を知らない。

### Error Categories and Responses

| 理由（欄 `reason`） | 起きる条件 | 要件 |
|---|---|---|
| `empty_path`・`no_place`・`not_found` | `Unresolved::reason()` のまま | 9.1 |
| `environment_variable` | `%名前%` を含み、ファイルが無い | 9.4 |
| `url`・`executable_resource` | 扱わない指し方 | 9.4 |
| `network_path` | 外部扱いの台本のネットワークのパス | 2.12 |
| `base64_unreadable` | base64 として読めない | 9.1 |
| `unreadable` | ファイルを読めない・画像でない・フォルダ・256 MiB を越える | 9.1 |
| `too_large`・`total_too_large` | 1 辺・合計の上限 | 2.11 |
| `clip_empty` | 切り抜きが空 | 5.4 |
| `decoder_unavailable` | WIC を用意できない | 9.1 |

- 読み込みのスレッドが落ちた: `is_ready` が切れた口を見て空の束で進む。`error!` を 1 行。
- D2D の絵を作れない: その画像だけ塗らない。場所は空いたまま残る（配置の後に分かるため）。

### Monitoring

| イベント | 水準 | 欄 | 出す所 |
|---|---|---|---|
| `inline_image_unavailable` | `warn!` | `ghost`・`written`・`last_tried`・`reason`・`detail` | InlineImageLoad |
| `inline_image_option_ignored` | `warn!` | `name`・`value`・`reason`（扱わない・重複） | compile |
| `inline_image_option_unreadable` | `warn!` | `name`・`value`・`reason` | compile |
| `inline_images_loaded` | `debug!` | `ghost`・`count`・`pixels`・`elapsed_ms` | InlineImageLoad |

`written`・`last_tried`・`value`・`detail` は `log_head` を通す。strict の記録（`strict::record`）はタグの綴りをそのまま書く今の形を変えない（9.7 の「今の記録は変えない」に入ると読んだ）。

## 実装で最初に測ること

実装の最初に、次の順で測る。答えは `research.md` に残し、違えば要件を直してから進む。**仮の答えが外れても、上の部品の分け方は変わらない**。

### Windows の技術の確かめ

| 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|
| 1 画素の全角空白＋字間で、横書き・縦書きとも送りが画像の幅に合うか（`GetClusterMetrics` と描いた位置・行の終わりのはみ出し） | 合う | `viewbox_draw_inline_image.rs` の行の組み方だけを、行内オブジェクト（`SetInlineObject`）に替える。束縛と COM の実装 1 つが増える。項目・配置・帯は変わらない |
| 縦書きで列を広げたとき、文字が列の中心に来るか | 来る（`UNIFORM`・基線は幅の半分） | `create_line_layout` に渡す幅と原点の寄せ |
| `ActorCarriers` のスレッドで `WicDecoderArm::new` が成功するか | 成功する | `inline_image_load.rs` のスレッドの起こし方（`spawn_build_worker` の形へ） |
| 32〜128 画素の PNG を読む時間 | 1 回の `Tick`（50 ミリ秒）より短い | 直す所は無い（始まりの遅れの目安として残す） |
| 待機中のフレームが確保なしで回るか | 回る（門の鍵を変えない） | `viewbox_draw_inline_image.rs` の一覧の手入れの場所 |

### SSP の測り（12.4）

| 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|
| 横書きの画像の上下の位置（3.4） | 下端そろえ | `rect_in_line` と `LineImages::text_drop` の式 |
| 行の高さ（3.5） | 文字と画像の高い方 | `LineHeights`。重なりを許すなら画像を行の高さに数えない |
| 縦書きの左右の位置と列の幅（3.6） | 中心そろえ・広い方 | `rect_in_line` と `LineHeights` |
| 画像の前後のすき間（3.2） | 置かない | `InlineImage::advance` と `rect_in_line` |
| 行の幅より大きい画像（3.8） | 縮めない | 縮めるなら、並べる大きさを配置の段で決める。`PositionedGlyph` に大きさの欄を足し、描画はその欄を読む |
| 範囲より背の高い画像（3.12） | 縮めない | 同上 |
| 文字の出る速さで何文字分か（7.1） | 1 文字分 | `compile.rs` の画像の腕の長さ 1 か所 |
| 読めない画像の場所（9.1） | 詰める | `state_inline_image.rs`。空けるなら、束に「大きさだけの画像」を入れる |
| 範囲の中の画像の見た目（8.4・8.7） | 帯は後ろ・下線なし | 塗る順（`viewbox_draw_record.rs`・`viewbox_draw_fade.rs`）と、下線の区間の除き方 |
| `opaque` と透過情報（4.3・4.4） | 透過情報のとおり | `InlineImageAlpha` → `UseSelfAlpha` の対応 1 か所 |
| はみ出す・逆の `--clipping`（5.3・5.4） | 重なる部分・出さない | `InlineImageTag::crop` |
| `--scaling=0 0`（6.8） | element定義と同じ（元の大きさ） | `InlineImageTag::placed_size` |
| 画像だけの行の高さ | 文字の大きさを下限にする | `LineHeights::close`。下限を外す |

## Testing Strategy

見た目と WIC のテストは Windows でしか走らない。純粋な計算は GPU も COM も使わない。

### Unit Tests
- `inline_image_tests.rs`（areka-parsers）: 3 つの形・大小無視・順の入れ替え・`opaque` と `use_self_alpha` の両方・効果の無い 3 語・扱わない指し方（1.2〜1.5・4.4・9.3〜9.5）。切り抜きは端・はみ出し・逆・不足・数でない値・重複（5.1〜5.7）、拡大縮小は `%`・`px`・基準辺・負・片方 0・`0 0`・上限（6.1〜6.8）。
- `base64_tests.rs`: 標準の例・空白入り・`=` なし・外の字・余り 1（2.8・10.3）。
- `drive_prepare_tests.rs`: 支度が済むまでの `Tick` を捨て、**済んだ後の `Tick` の時刻**が起点になり、2 つ目以降の合図の間隔が遅れの無いときと同じ（7.11・7.12）。待つ間の `Close` が直ちに `Interrupted` を返す。引き継ぎの頼みに答える。画像の無い台本は最初の `Tick` で始まる。
- `inline_image_load_tests.rs`: `ghost/master` だけを探す・`..`・絶対パス・置き場なしの base64（2.1〜2.4・2.10）。ネットワークの表の全行について、外部扱いでは**在る無しの確かめも読みも 0 回**、ゴースト自身では読む（2.12・2.13）。1 辺 4,096 と 4,097・2 つの合計のそれぞれで、ちょうどと 1 画素の超過・超過の次の小さい画像・同じ画像の 2 度書き・1 枚を違う矩形で何度も切り抜く台本・透過の指定だけが違う 2 枚（2.11）。`admit` が偽なら画素を求めない。理由ごとの記録が 1 度だけで 256 文字まで（9.1・9.4・9.6・9.7）。透過の 4 通り（4.1〜4.5）。
- `state_inline_image_tests.rs`: 1 序数・アンカーの題に入らない・束に無い画像は詰めて間が残る・`\c` で消える（1.6・7.1・7.5・8.3・9.1）。追記の始まりが画像の前・ちょうど・後（7.6〜7.9）は、つなぎ目の表の 5 行をそのまま並べる。画像がリンクの前・中にあるときの、追記で切った後の題も確かめる（8.3）。空回しと本番の項目が等しい。
- `segment_inline_image_tests.rs`: 画像の前後で塊が切れ、`BreakMemo` の答えが `segment_plan` と同じ（3.9）。
- `layout_inline_image_tests.rs`: 行の中・画像での折り返し・行より高い画像・文字より低い画像だけの行（後から文字が現れても画像の位置が変わらない）・行より広い画像・`\_l` の直後・改行の直後の画像・範囲より高い画像のスクロール・縦書き 2 方向・箱の領域（3.1〜3.12）。画像の無い台本の出力が今と同じ（3.13）。
- `choice_image_band_tests.rs`: 画像だけのリンク・文字と画像のリンク・高い画像と同じ行の選択肢。書体の上端の比が 0 でない偽の計測器でも確かめる（8.1・8.2・8.5。既定の書体だけでは誤りが見えないため）。

### Integration Tests
- `inline_image_sink_tests.rs`: 束 → 先渡し → 合図の順、読み込みのスレッドが落ちても進む、落ちた受け手が旗を立てる。
- `actor_inline_image_tests.rs`: 前のトークの合図が列に残る間は束が待つ、トークの終わりで束が空になる、画面の画像は残る、箱の場所でも同じ。
- `inline_image_script_tests.rs`: 台本から文字の層までを通す。別のゴーストへ切り替わった後も、台本を実行したゴーストの置き場から読む（2.5・7.10）。読み込みを止めた偽の受け手で、別のゴーストの台本が進む（9.8）。
- `compile_inline_image_tests.rs`・`check_script_judge_tests.rs`: strict と `check_script` が同じ点を同じ順に返す。座標の形は今と同じ答え（10.1〜10.5）。
- 既存の `consumer_ledger_agreement_tests.rs`・`zorder_wiring_tests.rs`・`drive_*_tests.rs` が通る。

### 見た目（WARP の読み戻し）
- `inline_image_readback_test.rs`: 装飾の無い行と有る行の両方で、画像の後ろの文字が、同じ場所に単独で描いた文字と画素で一致する（字間の指定の確かめ）。下端そろえ・縦書きの中心・透過 4 通り・切り抜きの縁のにじみなし・縮小と反転・帯が透けた所から見える・下線が画像に無い・フェードの途中（3.4・3.6・4・5・6・7.4・8.4・8.7）。
- `wic_arm_bytes_tests.rs`: 同じ画像を `decode` と `decode_bytes` で読んで画素が一致する。APNG・動く WebP は 1 枚目（2.6・2.7・2.9）。
- 既存の読み戻しのテストの画素が変わらない（3.13）。

### 実機（12.5）
横書きと縦書きのバルーンで、アイコン・高い画像・リンクの中のバナー・base64 の台詞を出し、`dump_balloon` で書き出して見る（10.6）。

## Security Considerations
- 外部から届いた台本に、相手の選んだ機械へ接続させない（NTLM の資格情報を渡さない）。判定は字面だけで行い、`exists` より前に置く。
- 画像の大きさは展開の前に見出しで確かめる。合計の上限で、1 つの台本が使う画素は、メモリと GPU のそれぞれで 256 MB に収まる（1 画素 4 バイトのとき）。上限は台本ごとなので、`\C` で追記を重ねれば、消えるまでの分は積み重なる。
- 絶対パスの画像は外部の台本でも読む（2.4）。画像でないファイルの中身は、画面にも記録にも出ない。

## Performance & Scalability
- 画像の無い台本の増分は、`prepare` の 1 回の走査と `is_ready` の 1 回だけ。フレームごとの増分は、行ごとに `images` が `None` かを見る分だけ。
- base64 の台本では、引数の文字列が受け手の数（文字の層を含めて 17 以上）だけ、先渡しと合図で複製される。100 KB の画像で一時的に 3.4 MB 以上になる。受け手の口を変えずに済むので受け入れる。重ければ、組み立てで番号に替えて束を別に渡す。
- 大きな画像を最初に描くフレームでは、UI のスレッドが画素を GPU へ上げる。4,096 四方で 64 MB になり、フレームが遅れうる（未測定）。

## 討議で決めたこと（2026-12-23）

開発者が 8 件とも推奨案で承認した。

1. **上限の数え方**: 元の画素と切り抜いた後の画素を別々に合計し、どちらも 6,400 万画素で止める。1 枚を何度も違う矩形で切り抜く台本が、GPU のメモリを上限なく使うのを防ぐ。絵を 1 枚にして一部だけ描く案は、切り口に隣の色がにじむおそれがあるので採らない。
2. **画像だけの行の高さ**: 文字の大きさを下限にする。SSP で測る。
3. **`CueSink::prepare`・`is_ready`**: `dola` の公開の口に、既定の中身つきで足す。
4. **ファイルの大きさの上限**: 256 MiB。要件 2.11 にも書いた。
5. **待つ時間の上限**: 置かない。応答しない場所の画像では、その台本だけが始まらないまま待つ。
6. **画像の部分の帯**: 文字の帯と画像の矩形の和にする。
7. **`%名前%` を含むパスの `check_script`**: 在る無しを見ず、いつも「無視した」と答える。
8. **base64**: 空白・改行と `=` の省略を許す。台本の全文と strict の記録は今のまま変えない。

## Risks

- 割り当てたドライブ（`Z:\…`）は、外部扱いの台本でも読む。相手が接続先を選べないため。
- 大きな画像を最初に描くフレームは遅れうる（「Performance & Scalability」・未測定）。
- `ScopeGate` の外で受け手を包む型を足す spec は、`prepare` と `is_ready` も内側へ渡す必要がある。忘れると画像が出ない。
