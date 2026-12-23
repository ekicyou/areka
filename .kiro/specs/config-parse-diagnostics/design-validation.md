# 設計の検証: config-parse-diagnostics

> 2026-12-23・この枝の `2c145287` と `origin/main` の `6c708d6d` で確かめた。クラウドの Linux で行ったので、Windows の組み立て・テスト・実機は確かめていない。
> `areka-parsers` は、作業用の場所に置いた小さいプログラムから今のコードを呼んで動きを見た。設計・要件・調べの文書は変えていない。

## 要約

登録したキーでしか引けない型 `Descript<F>` を軸にする設計は、今の読み手の形に合い、記録を 1 回だけ出す所も実際の呼び出しの道と一致した。一方で、7.3 を「保証できる」とする説明に抜け道があり、`balloon.名前` ブレスでは 3.1 を満たさず、`surfaces.txt` の登録には今の読みを変える所が 2 つある。どれも文書の直しと小さい部品の追加で閉じ、作りの骨組みは変わらない。

**判定: GO**（タスクを作る前に、下の重大な指摘 3 件を design.md に反映することを条件とする）

## 重大な指摘

### 🔴 指摘 1: キーの足し忘れが、全部のテストが緑のまま通る道が残っている

**問題**: 設計は「残る穴は、3 つの条件を全部満たす読み手だけ」と書くが、次の足し方はその条件に当たらず、型でも見張りでも止まらない。

| 足し方 | 通る理由 |
|---|---|
| `.map(parse_kv)`・`.flat_map(parse_kv)` | G1 の語は開き括弧つきの `parse_kv(` である。**今の `areka-nar/src/manifest.rs:240` が `.flat_map(parse_kv)` と書いていて、この語に当たらない**。許可表の行に実体が在ることの検査も、このファイルで赤になる。G2 の `decode(` も同じ |
| `shell_target.rs` が手に持つ `surfaces.txt` の文面を `split('\n')`・`split_once(",")`・`splitn(2, ',')`・`find("maxwidth,")` で読む | G3 の語は `.lines()`・`split_once(',')`・`split(',')`・`b'\n'` だけである |
| `shell/` の新しい読み手が、ブレスの本体を `match fields.as_slice() { [key, v, ..] if key == "…" => … }` で読む | G4 の語に無い。**今の `decode.rs:818` が `name` をこの形で読んでいる**。`surface_lines(body)` は本体を引数に受けるので、呼ぶ側は登録を通す前の本体を持っている |
| ゴーストのファイルを `read_descript::<Shell>(path)` で開き、シェルのキーを引く | パスと種類 `F` が結び付いていない。型だけの小さい見本を `rustc` で組み、通ることを確かめた |
| 目録の共通の読み（`Descript<AnyDescript>`）で、1 種だけに登録したキーを引く | どの組が `ReadIn<AnyDescript>` を満たすかが書かれていない。どの組でもよいとすると、`craftmanurl`（バルーンだけの登録）をゴーストから読んでも組める。これは `property-catalog-lists` が予定している足し方である |
| 別のクレートで `enum Mine {}` と `impl ReadIn<Mine> for (Shell,) {}` を書く | `ReadIn` は公開の trait で、外からの実装を禁じていない。見本で組めた |

**影響**: 議題 5 で「テストを弱めない」と決めた要件が満たされない。読んでいるキーを「未対応」か「誰も定めていない」と記録する。
**直し方**:
1. G1 は `parse_kv`・`parse_kv_lowercased`、G2 は `charset::decode` と取り込んだ `decode` を、開き括弧の無い語で数える。公開の `decode_readme` も G2 に足す。
2. G3 に `split('\n')`・`split_once(",")`・`splitn(`・`split_terminator(`・`.find(`・`.contains("` を足す。許すファイルの数は今の数で止める。
3. G4 に `as_slice()`・`split_first()`・`iter().next()` を足す。あわせて、本体を持つ `Token::Brace` を開くのは `parse.rs` だけにし、画像・箱・描けない行の読み手には `ReadLine` の列だけを渡す。表に出てくる `ReadBrace` を「Lexer・Brace」の節で定義する。
4. `ReadIn<AnyDescript>` を満たすのは、ゴースト・シェル・バルーンの 3 種を全部含む組だけと書く。`type`・`menu`・`icon` などは、種類の決まった `Descript` で引く。
5. パスと種類を結び付ける。`GhostDescript(path)` のようにファイルの場所ごとの入口を分けるか、`read_descript::<…>` の種類とファイルの組を見張りの許可表に載せる（G8）。
6. `ReadIn` と `FileKind` に非公開の親 trait を付け、外から実装できなくする。`compile_fail` の見本を 1 つ足す。
7. 「残る穴」の節を、直した後に残るものに書き直す。

**要件**: 7.3・2.3 **根拠**: design.md「要件 7.3 の守り」「見張りのテスト」「DescriptTable」

### 🔴 指摘 2: `balloon.名前` ブレスの書き間違いが、どの記録にも出ない

**問題**: 設計は `balloon.*` の本体を全部「読む」に数え、「当てはまらないキーは今の `BraceKeyIgnored` が知らせる」と書く。実際の `BraceKeyIgnored`（`areka-emo-compose/src/boxes.rs` の `split_brace`）が知らせるのは、`windowposition.*`・`use_self_alpha`・`use_input_alpha` の 3 種だけである。`origim.x,3` や `font.colour.r,0` は `balloon::parse` が引かないだけで、黙って捨てられる。
**影響**: 3.1 の「areka が読まず、ukadoc も載せていない行」に当たるのに記録されない。`balloon.*` は areka だけの書き方なので、作者が間違いに気付ける場所がほかに無い。
**直し方**: `balloon.*` の本体も登録で分ける。
- 読む: `size`・`font.follow` と、`(Balloon, Face)` で読めるキー。
- 数えない: 上の 3 種（今の記録が在る）。
- ukadoc のバルーンの表に在って areka が読まないキー（`anchor.*` など）: 未対応に数える。`doc/COMPAT_ARCHITECTURE.md` の 386 行目が「バルーンの descript.txt の同じ名前のキーと同じ意味」と定めているためである。
- ほか: 知らない行。
- `split_brace` の `table.remove("size")` も登録の値で引く形にし、7.3 の守りに入れる。
- `unread_tests.rs` に「`origim.x` で 1 件・`origin.x` で 0 件」の対を足す。

`*.cursor` は同じ扱いのままでよい。読めない行は全部 `RowUnreadable` になることを確かめた。
**要件**: 3.1・7.1 **根拠**: design.md「`surfaces.txt` の証明」の `balloon.名前` の行、「Unread」の表

### 🔴 指摘 3: `surfaces.txt` の登録が、今の読みと 2 か所で食い違う

**問題 A（今の記録が消える）**: `decode_animations` は、番号を確かめてから `.` の後ろを見る。そのため `animationA.patturn0` と `animation.name` にも、今は `UnreadableNumber` が出る（動かして確かめた）。設計の `SurfaceKey` は `Interval`・`Option`・`Pattern` の 3 つしか持たないので、この行は読み手に届かず、今の記録が消えて「知らない行」に替わる。
**問題 B（読む面が変わる）**: 設計は見出しの判定を `brace_kinds` に任せる。今の `is_brace_name` は `surface.alias`・`char0.surface.alias` も見出しの候補にするが、`brace_kinds` ではどの種類でもない。次の文面は、今は面が 0 個である（動かして確かめた）。候補から外れると `surface0` が見出しに選ばれ、面が 1 個できる。

```text
surface0
surface.alias
{
element0,overlay,a.png,0,0
}
```

`balloon-directional-offset-keys` の設計も、「`balloon.offsetx` は見出しの候補から外すが、`{` の直前に在れば箱として読む」と決めている。2 つの判定を 1 つにすると、この決めを書けない。
**影響**: 3.6（今の記録の内容を変えない）と 6.1（読み取る値を変えない）に反する。検索した範囲では、今のテストはどちらの入力も持っていない（在るのは `animationx.interval` だけで、これは `Interval` の値で拾える）。そのため赤にならない見込みである。
**直し方**: ⑴ `SurfaceKey` に、番号の読めない `animation*.` の行を表す値を足し、今の `UnreadableNumber` へ渡す。番号の判定は `parse::<u32>` と同じにする（桁あふれも含む）。⑵ `is_brace_name`（見出しの候補か）は今の条件のまま `brace.rs` へ移し、`brace_kinds`（誰が読むか）と別の関数にする。「ほかの spec との順」の `is_brace_name` の説明も直す。⑶ 上の 2 つの入力を、移し替えの前に今の答えでテストに固定する。
**要件**: 3.6・6.1 **根拠**: design.md「Lexer・Brace」「変えるファイル: `surfaces.txt` の読み」

## 良い所

- **登録と判定が同じ 1 行から出る。** 種類（`F`）と大小の扱い（`Exact`・`Folded`）を型に入れたので、`get`・`format!`・表を回す・`remove` の 4 通りのうち、`Descript` を通るものは組み立てで止まる。1.3 と 2.6 の判定も読み手とずれない。
- **記録を出す所が、実際の呼び出しの道と合っている。** バルーンはスコープの輪の後でパスごとに 1 回、スコープの追加は無言、宛先を分けて今の件数のテストを変えない、という決めをコードで確かめられた。

## 小さな指摘

| # | 指摘 | 直し方 |
|---|---|---|
| 1 | `surface.append*` の `name` は今の読み手が読まない（`decode_append_block` は面の名前を読まない。動かして確かめた）。設計は `SurfaceKey::Name` を両方のブレスで「読む」に数える | 読む行の判定にブレスの種類（`Surface`・`Append`）を渡し、追記の `name` は未対応に数える |
| 2 | `char0.surface.alias` は ukadoc の `char*.surface.alias` に当たるが areka は読まない。「Unread」の表に、この見出しの行が無い | 「ukadoc に在って読まない `%.surface.alias`」の行を足す。見出しを未対応 1 とし、本体は名前が自由なので数えない |
| 3 | ゴーストの `char0.name`・`char1.name` は ukadoc の `char*.name` に当たるのに、「同じ形の読むキーが在る」の決まりで warn になる。`char1.menu` は未対応になり、扱いがそろわない。2.7 は ukadoc の項目で決めると書く | ukadoc が `*` で書く番号（`char*`・`bindgroup*`）は未対応、番号を名指す形（`arrow0`・`arrow1`）だけ warn にする。先頭が 0 の番号（`char02.`）は warn のままでよい |
| 4 | `ghost-material-metadata` の行に、足りない移し替えがある。同 spec は `load_shell_target_with` の前半を `read_shell_front` へ移し、`SurfaceInventory::descript`・`material_flags`・`swap_default_surfaces` で表を受け、シェルの `*.seriko.defaultsurface` を読む。`LoadRecords::Silent` も足す | 行に、⑴ `%.seriko.defaultsurface` の組を `(Ghost, Shell)` にする、⑵ 3 つの型を `Descript` にする、⑶ `config:` の記録は `load_shell_target_with` に残し、`read_shell_front` は調べた結果を返すだけにする、を足す |
| 5 | 読み手は 24 でなく **25 ファイル** である（表の `{…}` を展開して数えた）。テストの 61 は、同じ検索で一致した（`ukadoc-survey` 3・`wintf` 1 を除く） | 24 を 25 に直す（3 か所: 案の比べの表・「変えるファイル」の見出し・「タスクの見込み」） |
| 6 | G2 の「`charset` を引き込むファイル」が広く読める。`areka-shiori-client` の 2 ファイルと `areka-update` の 2 ファイルも、`charset` の語と `decode(` を持つ | 「`areka_parsers::charset` を引き込むファイルと、`areka-parsers` の中」と書く |
| 7 | `FileFindings` は `sample`・`text` の欄で行の原文を公開する。読み手が `findings()` から未登録のキーの値を取り出せる | 欄を `pub(crate)` にし、外へは `records()`・`is_empty()` だけを見せる。検体のテストは `areka-parsers` の中に在るので困らない |
| 8 | 着せ替えの番号の崩れを数えない条件が、今の warn の条件（`char` で始まり、`.bindgroup` か `.bindoption` を**含む**）と同じだと書かれていない | `BindKeyFault::Scope` の条件を今の式のまま書き、`char0.bindgroup3.addid` をテストの対に足す |

## 確かめたこと

| 見た点 | 結果 |
|---|---|
| **1 回だけの記録**: 起動・ゴーストの切り替え・別のゴーストの呼び出し | 一致。どれも `prepare_ghost_windows` から `load_descript_source_for_shell` を 1 回通る。シェルは採寸が `Quiet`、資産が `Emit` |
| シェルの切り替え・読み直し | 一致。`switch_assets.rs` の `build_shell` が 1 回。バルーンは `load_balloon_author_dpi`・`load_scope_windowpositions` だけを通り、記録を出す `build_balloon_scopes` は通らない |
| バルーンの切り替え・読み直し | 一致。`build_balloon` から `build_balloon_assets` を 1 回 |
| `\![reload,descript]` | 一致。ゴーストの指定にはシェルの段が必ず続く（`reload.rs` の `skin_steps`） |
| スコープの追加 | 一致。`build_balloon_assets` の本番の呼び手は、切り替えの `switch_assets.rs:313` とスコープの追加の `scope_build.rs:160` の 2 つだけで、後者の入口を分ければ無言になる |
| `--offline-dump` | 一致。ゴーストは `read_ghost_names`・`resolve_with_shell`・`read_ghost_compose_mode` で読み、記録を出す関数を通らない。終了コードは写した warn と error だけで決まる |
| **値を変えないこと**: `get_folded` と `parse_kv_lowercased` | 一致。大小違いも後の行が勝ち、勝った値が空なら無くなる |
| バルーンの 2 層 | 一致。面のファイルに在れば、空の値でも `descript.txt` に勝つ |
| `balloon.syncscale` | 今はゴーストとシェルを綴りごとに重ねてから、正典の綴りを別名より先に選ぶ。綴りごとに「シェル、無ければゴースト」と引けば同じになる。シェルの中で正典と別名を先に選ぶと、ゴーストの `sakura.` とシェルの `char0.` が在るときに値が変わるので、この順を守る |
| `declared_scopes` | `mentioned_scopes` で同じ答えを作れる。`kero.` で始まるキーを見るのはシェルだけで、ゴーストは `kero.name` だけを見る |
| **クレートの向き** | 一致。`areka-placement` は `areka-emo-present` を使い、`areka-ghost` は描画のクレートに頼らない |
| **ukadoc**（MCP で引いた） | `menu.*` の 29 項目、`mousecursor*`、`%.name`、`%.balloon.defaultsurface`、`seriko.*`、`communicatebox.*`、`collisionoption` の 2 項目は表に在る。説明文だけに在る `menu.*.color.{r,g,b}` も一致。面のファイルで「設定不可（無意味）」とされる 7 つも一致。`seriko.` は 77 件のうち 40 件を見た。表の全部は突き合わせていない |
| **ほかの設計** | `shell-surfaces-split-files` の「`collision-sort` はファイルを締める所で知らせる」、`keyframe-definition` の `lex_with_lines`・`BraceLines`・`shell_target_issue_log.rs`、`balloon-canon-residue`・`shell-tooltip` の足すキーと見出しは、この設計の表と合う。食い違いは指摘 3 と小さな指摘 4 |
| **要件の対応** | 全部の番号に部品が当たっている。中身が届いていないのは 3.1（指摘 2）・3.6 と 6.1（指摘 3）・7.3（指摘 1） |

## 判定と次の手順

**GO。** 骨組み（登録の型・純粋な判定・読み込む側での記録）は今の作りに合い、3 件の指摘はどれもその中で直せる。設計を作り直す必要は無い。

1. 設計の話し合いで、指摘 1〜3 の直し方を決めて design.md に反映する。
2. 小さな指摘 3（`char0.name` の水準）と、指摘 2 の「`balloon.*` の中の `anchor.*` を未対応に数えるか」は、開発者の答えが要る。
3. 反映の後に `/kiro-spec-tasks config-parse-diagnostics` へ進む。指摘 3 の今の答えを固定するテストは、`brace.rs` への移し替え（タスク 12）より前に置く。
