# 設計: ghost-alias-file

## Overview

**Purpose**: 古い作りのシェルを使うゴーストの利用者に、シェルの面の別名（シェルのフォルダの `alias.txt`、`surfaces.txt` の `sakura.surface.alias`・`kero.surface.alias`・`char<N>.surface.alias`、surface ブレスの `name,定義名`）が SSP と同じに効く表示を届ける。台本の `\s[…]` は、話しているキャラクターの別名で解く。

**Users**: どっとさくらのように `alias.txt` で「持っていない面の番号を持っている面へ付け替える」シェルの利用者と、`name,定義名` で面に名前を付けるシェルの作者が使う。台本の検査（MCP の `check_script`）を使う開発者も、再生と同じ答えを得る。

**Impact**: 今の areka は別名の表を 1 つしか持たず（`kero.surface.alias` だけ）、数字の指定は別名を見ずに番号として返す。本設計で、別名の表はキャラクターごとの表と全キャラクター共通の名前の表に分かれ、面の指定を解く口はキャラクターを受け取り、数字の指定でも別名を先に引く。シェルの読み直しで今の面を出し直す合図は、台本の `\s` と分けて「解いた面を出す」種類（`CueCommand::ShowSurface`）にし、別名を通さない。既定の検体 emo2 の相方は `\1\s[0]` が面 0 から面 2100 へ、`\1\s[10]` が面 10 から面 2110 へ変わる（SSP と同じ）。

### Goals

- シェルのフォルダの `alias.txt` を `surfaces.txt` の別名のブレスと同じ書き方で読み、名前ごとに混ぜる（同じ名前は `surfaces.txt` が勝つ）。
- 本体・相方・3 人目からのキャラクターの別名を、それぞれのキャラクターの面の指定だけに効かせる。
- 数字の指定は別名を先に引き、`-1` は常に非表示にする（SSP/2.9.38 の測り）。
- `name,定義名` を全キャラクターから引ける名前として載せる。
- 再生・文字の層・台本の検査の 3 つの道が、同じ解決器で同じ答えを返す。
- 決定論のテストで固定し、どっとさくらの実機で `\0\s[9]` が面 7 になる証跡を残す。

### Non-Goals

- ゴーストのフォルダの `ghost/master/alias.txt`（MAKOTO の DLL の付け替え・`makoto-dll-host` の持ち場）。
- 番号を複数書いた別名で毎回どれかを選ぶこと（今の「並びの先頭」を保つ）。
- 分けた surfaces のファイル（`surfaces**.txt`・`shell-surfaces-split-files` の持ち場）。
- 3 人目からのキャラクターの窓（`extra-character-windows` の持ち場）。本 spec は表を持つまで。
- 無い面を指したときに既定の面を出すこと（`seriko-missing-surface-default` の持ち場）。
- descript の既定の面（`sakura.seriko.defaultsurface` など）に別名を当てること。起動の面と読み直しの既定の面は、今と同じく番号のまま別名を通さずに出す（SSP は起動の台本がすぐ面を指すので測れなかった・設計の討議の議題 2）。
- `surface.append` ブレスの中の `name` 行。正典の `name,定義名` は surface ブレスの項目なので、追記のブレスでは読まない。

## Boundary Commitments

### This Spec Owns

- シェルの別名の読み: 別名のブレスの持ち主（キャラクターの番号か「面の名前」）の見分け、surface ブレスの `name,定義名` の読み、`alias.txt` の読みと `surfaces.txt` の読みとの混ぜ方。
- 別名の表の形（`SurfaceKeys`）と、それを畳む順（後勝ち・`alias.txt` を先に畳む）。
- 面の指定を解く規則（`-1` → キャラクターの別名 → 面の名前 → 番号 → 解けない）と、その規則を持つ唯一の関数（`SurfaceResolver::resolve`）。
- 面の指定を解く口がキャラクターを受け取る形（再生・seriko の文字の行き先・文字の層の閉包・strict と `check_script` の `SkinLookup`）。
- 解いた面を別名を通さずに出す合図 `CueCommand::ShowSurface { id }` と、その受け手（seriko・文字の層・dola の分類・ghost の記録の種別名）。送り手はシェルの読み直しの出し直し（`shell_carry::emit_shows`）だけで、台本からは作らない。
- 網羅台帳の 3 行（別名の行・`name,定義名` の行・シェルのページの行の注記）と `doc/COMPAT_ARCHITECTURE.md` §8 の本 spec の節。

### Out of Boundary

- 面の絵の読み方・合成・面の切り替えの見え方・無い面の扱い（記録と表示の扱いは今のまま）。
- バルーンの面の指定（`\b[…]`）の解き方（`resolve_balloon_key` は触らない）。
- 着せ替え（bind）の解き方（`BindResolver`）。
- 文字の層の描画（`balloon-text-visual-tree` の持ち場）。本 spec が文字の層に入れるのは閉包の型の 1 か所と、閉包に話し手を渡す 1 か所だけ。
- `surfaces.txt` を読めないときの扱い（今の `error!`＋失敗のまま）。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-parsers` ← `areka-emo-compose` ← `areka-seriko` ← `areka-runtime` ← `areka`。`areka-emo-present` は parsers と emo-compose を使う。`areka-emo-text` は seriko の型を名指ししない（閉包で受ける）。
- 新しい外部クレートは足さない。文字コードは `areka_parsers::charset::decode`、字句は `shell::lexer`、キャラクターの接頭の見分けは parsers の `package::resolve_bind::split_scope`（bindgroup と同じ規則）を使う。
- 実機の確かめは `real-run-kit` と `sample-ghost-kit`（検体の写しはワークツリーの `target\` の下）。

### Revalidation Triggers

- `SurfaceResolver::resolve` の引数（話し手が増えた）・`SkinLookup::resolve_surface` の引数・emo-text の `SurfaceKeyResolver` の型。これらを呼ぶ・実装する spec（`balloon-text-visual-tree`・`seriko-missing-surface-default`・`check-script-arg-checks`）は合わせ直す。
- `SurfaceAlias` の欄（`owner`）と `AliasOwner`・`EmoWorld::alias_snapshot()` の戻りの型（`SurfaceKeys`）・`ShellBoxAssets::aliases` の型。`animated-image-import`・`element-clipping-option`（`shell/{model,decode}.rs`・`fold.rs`）は本 spec の後に取る。
- 「シェルのフォルダの別のファイルを読んで `Shell` に混ぜる」形（`shell-surfaces-split-files` が同じ形を使う）。
- 3 人目からの表（`extra-character-windows` が窓を出すときに `char<N>` の表を使う）。
- dola の `CueCommand` に足す `ShowSurface { id }`（`CueCommand` を網羅して受ける所は全部この種類を受ける）。
- 数字の指定の答え（emo2 の相方の面が変わる）。emo2 の相方の面の番号を期待に持つテストを足す spec は、別名を先に引く答えで書く。

## Architecture

### Existing Architecture Analysis

- 読み込みの入口は `areka-emo-present` の `shell_target::load_shell_target_with`（1 か所）で、起動・シェルの切替・採寸・`offline_dump` が全部ここを通る。`alias.txt` の読みをここから呼べば全部の道に届く（1.8）。
- `surfaces.txt` の読み（`parse_all`）は純関数で、別名は `Shell.aliases` と登場順の `Shell.definitions`（`DefRef::Alias`）に積まれる。fold（`fold_shell_with`）が登場順に `AliasMap` へ後勝ちで畳む。
- scope ごとに `EmoWorld` を組むが、全部同じ `Shell` から組むので別名の表はどの World でも同じ。解決器（`SurfaceResolver`）は先頭の World の `alias_snapshot()` から 1 つ作り、再生・文字の層・事実（`SkinFacts`）が同じ材料を使う。この「同じ材料から作る」形は保つ。
- 話し手は合図の `cue.actor`（`ActorKey`・本番は `compile.rs` が `scope.to_string()` で作る数字の綴り）が持つ。strict と `check_script` はスコープを `u32` で持つ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    AliasTxt[alias.txt] --> AliasFileLoader
    SurfacesTxt[surfaces.txt] --> ParseAll[parse_all]
    AliasFileLoader --> ParseAliasFile[parse_alias_file]
    ParseAliasFile --> Merge[prepend_aliases]
    ParseAll --> Merge
    Merge --> ShellModel[Shell aliases with owner]
    ShellModel --> Fold[fold_alias]
    Fold --> AliasMap[AliasMap holds SurfaceKeys]
    AliasMap --> Snapshot[alias_snapshot]
    Snapshot --> Resolver[SurfaceResolver resolve actor key]
    Resolver --> Playback[seriko playback]
    Resolver --> LooperText[seriko text routing]
    Resolver --> TextClosure[emo-text closure]
    Resolver --> Facts[SkinFacts strict and check_script]
```

**Architecture Integration**:
- 選んだ形: 今の部品を広げる（gap 分析の案 A）。新しい部品は `alias.txt` の読み手と別名の表の型 `SurfaceKeys` だけで、解く規則は `SurfaceResolver::resolve` 1 つに集める（数字と別名の順・キャラクターと名前の優先を 1 か所で読める）。
- 責務の分け目: 読み（parsers）は持ち主つきの別名を書いた順に並べるだけ。畳み（emo-compose）は後勝ちで表にするだけ。解き（seriko）は規則を持つ。呼ぶ所（seriko の actor・looper、runtime、emo-text、areka の MCP）は話し手を渡すだけ。
- 保つ形: `load_shell_target_with` の 1 つの入口・登場順の定義の流れ・同じ材料から作る解決器・`SurfaceResolver::new(aliases)` の形（呼ぶ 6 か所の支えはそのまま）。
- steering: 決定論（`BTreeMap`・登場順）・ログ無しの失敗経路を作らない（`alias.txt` の読めないは `warn!`）・1 ファイル 1,000 行（`shell_target.rs` には呼び出しと宣言だけ）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み | `areka-parsers`（既存の lexer・decode・charset） | 別名のブレスの振り分け・`name` 行・`alias.txt` の別名だけの読み | 新しい依存なし |
| 表 | `areka-emo-compose`（bevy_ecs の Resource・`BTreeMap`） | `AliasMap(SurfaceKeys)` | 決定論の並び |
| 解き | `areka-seriko` | `SurfaceResolver`・`SkinLookup` | 純粋・副作用なし |
| 記録 | `tracing` | `alias.txt` の読めない・崩れの `warn!` | 構造化フィールド `path`・`error` |
| 実機 | `real-run-kit`・`sample-ghost-kit`・areka の MCP | どっとさくらの `\0\s[9]` の証跡 | 写しは `target\` の下 |

## File Structure Plan

### New Files

```
crates/areka-parsers/src/shell/
├── alias_file.rs               # alias.txt の文面から別名のブレスだけを読む parse_alias_file と、Shell の先頭へ別名を差し込む prepend_aliases
└── alias_file_tests.rs         # 上の 2 つの檻（surface ブレスを読まない・崩れ・差し込みの番号の付け直し）
crates/areka-emo-compose/src/
└── surface_keys.rs             # SurfaceKeys（キャラクターごとの別名・全キャラクター共通の面の名前・後勝ちの insert）
crates/areka-emo-present/src/
├── shell_target_alias_file.rs  # シェルのフォルダの alias.txt を開いて読み、記録を出し、Shell に混ぜる（load_shell_target_with から 1 回呼ぶ）
└── shell_target_alias_file_tests.rs
crates/areka-emo-present/tests/fixtures/alias-file/   # 検体: alias-only・both・ghost-level（下の Testing Strategy）
crates/areka-runtime/src/
└── assets_alias_tests.rs       # 本物の検体（dot_sakura・emo2）で 3 つの道の答えがそろうことの檻
crates/areka/tests/
└── dot_sakura_alias_real_run.rs # 実機: どっとさくらの \0\s[9] が面 7・\1\s[13] が面 11
```

### Modified Files

**dola**
- `src/cue/command.rs` — `CueCommand::ShowSurface { id: u32 }` を足す（解いた後の面の番号・別名を通さない・台本からは作らない）。
- `src/cue/sink.rs` — `cue_target_of` で `ShowSurface` を `Shell` に分ける。

**areka-ghost**
- `src/sink.rs` — `command_kind` に `"ShowSurface"`。

**areka-parsers**
- `src/shell/model.rs` — `SurfaceAlias` に `owner: AliasOwner` を足し、`AliasOwner`（`Character(u32)`・`SurfaceName`）を足す。`ShellIssue::message_in(file)` を足し、`message()` は `message_in("surfaces.txt")` にする。`Shell.aliases` の注記を「持ち主つきの別名と面の名前」に改める。
- `src/shell/decode.rs` — `dispatch_block` の別名の枝を `split_scope` で見分ける形にし（`sakura`→0・`kero`→1・`char<N>`→N は 2 以上）、`decode_alias_block` に持ち主を渡す。surface ブレスの本体の `name,定義名` 行を `AliasOwner::SurfaceName` の別名として、その面の定義の直後に積む。接頭の無い `surface.alias` は今のまま読まない。
- `src/shell/mod.rs` — `alias_file` と兄弟のテストの宣言、`AliasOwner`・`AliasFile`・`parse_alias_file` の公開。
- `src/package/mod.rs`・`src/package/resolve_bind.rs` — `split_scope` を crate の中から使えるようにする（`pub(crate)` と再公開の 1 行）。
- `src/shell/{decode_charset_tests,decode_tests_alias_tests,parse_tests,validation_tests}.rs` — `SurfaceAlias` の字面に `owner` を足す。`decode_tests_alias_tests.rs` に持ち主・`name` 行の檻を足す。

**areka-emo-compose**
- `src/world.rs` — `AliasMap(pub SurfaceKeys)` に替え、`alias_snapshot() -> SurfaceKeys`、`resolve_alias(character, key)` にする。内側のテストを持ち主つきに直す。
- `src/fold.rs` — `fold_alias` が `owner` で `SurfaceKeys::insert` を呼ぶ（後勝ち）。知らない持ち主は `warn!` で飛ばす。
- `src/lib.rs` — `mod surface_keys;` と `pub use surface_keys::SurfaceKeys;` の 2 行を足す（既存の `pub use world::{…}` の行は触らない）。
- `src/fold_tests.rs` — `AliasMap` の引き方と字面を直し、キャラクターごと・後勝ち・`alias.txt` が先の檻を足す。
- `src/world_quiet_tests.rs` — `resolve_alias("せいかん")` を `resolve_alias(1, "せいかん")` に（期待は同じ）。
- `src/plan_test_support.rs` — `FoldSnapshot` の 2 つ目の型を `SurfaceKeys` に（1 行と注記）。**同じウェーブの調整が要る**（Open Questions 1）。
- `src/log_firing_tests.rs` — `world.resolve_alias("nope")` を `world.resolve_alias(0, "nope")` に（1 行・期待は同じ）。**同じウェーブの調整が要る**（Open Questions 1）。

**areka-emo-present**
- `src/shell_target.rs` — `parse_all` の直後に `alias_file::merge_shell_alias_file(shell_dir, shell, records)` を 1 回呼ぶ 1 行と、`#[path = "shell_target_alias_file.rs"] mod alias_file;` と兄弟のテストの宣言だけを足す（今 941 行）。
- `src/presenter/snapshot.rs` — `alias_snapshot(target)` の戻りを `Option<SurfaceKeys>` に。
- `src/presenter/snapshot_tests.rs` — `SurfaceAlias` の字面と期待の型。

**areka-seriko**
- `src/resolve.rs` — `SurfaceResolver` が `SurfaceKeys` を持つ。`new(aliases)` は形を保ち（全キャラクター共通の名前の表として受ける）、`from_keys(keys)` を足す。`resolve(key)` を `resolve(actor, key)` に替え、解く規則をここに集める。内側のテストを直し、順の檻を足す。
- `src/skin_facts.rs` — `SkinLookup::resolve_surface(scope, key)`・`SkinFacts::from_keys`・`with_shells(keys, shells)`。`new(aliases, …)` は形を保つ。
- `src/actor.rs` — 791 行目の `resolver.resolve(key)` を `resolver.resolve(&cue.actor, key)` に。778 行目の Shell 系の内訳で `ShowSurface { id }` を `SurfaceTarget::Show(id)` として受ける（別名を通さない）。`judge` で `ShowSurface { id }` を `shell_has(scope, id)` で判定する（無い面は `SurfaceAbsent`・解けないは起きない）。
- `src/looper_trigger.rs` — 202 行目を `resolver.resolve(scope, key)` に（`scope` は `&cue.actor`）。`ShowSurface { id }` は `SurfaceTarget::Show(id).for_text(...)` で同じ `follow_surface` へ。
- `src/actor_strict_tests.rs` — `with_shells(BTreeMap::new(), …)` を `with_shells(SurfaceKeys::default(), …)` に（178 行目）。
- `src/skin_facts_tests.rs` — 68 行目の `SkinLookup` の呼び方を `resolve_surface(scope, key)` に。
- `src/settle.rs` — 変えない（空の名前の表の解決器で番号の合図を送るだけなので、別名を先に引く規則でも番号のまま）。
- `tests/common/mod.rs` — 64 行目の `SurfaceResolver::new(snapshot)` を `from_keys(snapshot)` に。
- `tests/regression.rs` — emo2 の本物の表で期待が動く 2 つと前提が外れる 1 つを直す（Testing Strategy の「期待が動くテスト」）。

**areka-runtime**
- `src/shell_carry.rs` — `emit_shows` が送る合図を `CueCommand::Emote { key: id.to_string() }` から `CueCommand::ShowSurface { id }` に（1 か所）。
- `src/shell_carry_tests.rs` — 出し直しの合図の期待を `ShowSurface` に。
- `src/assets.rs` — `SurfaceResolver::from_keys(keys)`。注記の「alias スナップショットは scope 非依存」を「別名の表はキャラクターごとの表を全部持つので、どの World から採っても同じ」に改める。兄弟の `assets_alias_tests.rs` の宣言。
- `src/shell_box_assets.rs` — `ShellBoxAssets::aliases: SurfaceKeys`、閉包を `move |actor, surface| resolve_for_text(&resolver, &surface_ids, actor, surface)`、`resolve_for_text` は `SurfaceRef::Key(key)` を `resolver.resolve(actor, key)`、`SurfaceRef::Id(id)` を `SurfaceTarget::Show(id)` として `for_text` へ。
- `src/skin_facts_copy.rs` — `SkinFacts::from_keys`・`with_shells(keys, …)`。
- `src/assets_tests.rs` — 117〜131 行目の `boot.resolver.resolve("通常")` などに話し手 `1` を渡す（期待は同じ）。
- `src/shell_box_assets_tests.rs`・`src/skin_facts_copy_tests.rs` — 相方の名前を引く所に話し手 `1`／スコープ 1 を渡す（期待は同じ）。`SkinLookup` の呼び方を直す。

**areka**
- `src/mcp/check_script_judge_tests.rs` — `impl SkinLookup for Table` の `resolve_surface(scope, key)`（1 か所）。
- `src/runtime_tests/strict_judges_tests.rs` — `aliases: aliases()` を `aliases: aliases().into()` に（159 行目）。
- `src/runtime_tests/spine_conformance_script.rs` — 撫での段の期待（762〜767 行目）を面 10 から面 2110 に、729・760〜761 行目の注記を直す。`spine_conformance_lap_tests.rs` の 19〜20・635 行目の注記も直す。

**areka-emo-text**（**`balloon-text-visual-tree` と調整する**・Open Questions 1）
- `src/actor.rs` — 204 行目の `SurfaceKeyResolver` を `Box<dyn Fn(&ActorKey, SurfaceRef<'_>) -> SurfaceKeyOutcome>` にし（型の 1 行と注記）、隣に `SurfaceRef`（`Key(&str)`・`Id(u32)`）を足す。426 行目の全域クリアを要さない種類の並びに `ShowSurface { .. }` を足す。
- `src/lookahead.rs` — `advance_state`（30・35 行目）と `TalkLookahead` の 3 つの関数の引数（118・180・231 行目）を `Option<&dyn Fn(&ActorKey, SurfaceRef<'_>) -> SurfaceKeyOutcome>` にし、33〜35 行目で `Emote { key }` は `resolve(&cue.actor, SurfaceRef::Key(key))`、`ShowSurface { id }` は `resolve(&cue.actor, SurfaceRef::Id(*id))` を呼ぶ。
- `src/state.rs` — 610 行目の文字状態機械が消費しない種類の並びに `ShowSurface { .. }` を足す。
- テストの閉包の引数だけ: `src/actor_test_support.rs`（384）・`src/actor_box_tests.rs`（65）・`src/actor_lookahead_shapes_tests.rs`（390）・`src/lookahead_tests.rs`（59・107・137・586・673・728）・`tests/box_attach_test.rs`（94）・`tests/shell_balloon_fixture_test.rs`（80）。`lookahead_tests.rs` に話し手が閉包へ届く檻と、`ShowSurface` が `SurfaceRef::Id` で閉包へ届く檻を足す。

**文書**
- `doc/ukadoc-coverage/ledger/assets.toml` — 6002 行目の別名の行・7301 行目の `name,定義名` の行・8257 行目のシェルのページの行の注記。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に本 spec の節を 1 つ足す。

## System Flows

### 面の指定を解く規則

```mermaid
graph TB
    Start[key and actor] --> MinusOne{key is minus one}
    MinusOne -->|yes| Hide[Hide]
    MinusOne -->|no| HasChar{actor is a number with its own alias for key}
    HasChar -->|yes| ShowAlias[Show first id of alias]
    HasChar -->|no| HasName{surface name for key}
    HasName -->|yes| ShowName[Show id of name]
    HasName -->|no| Numeric{key is a number in u32}
    Numeric -->|yes| ShowNumber[Show number]
    Numeric -->|no| Unresolved[Unresolved]
```

- `-1` の判定は今と同じく `i64` で読む（`-01` も `-1`）。別名の表に鍵 `-1` があっても見ない（3.3）。
- 別名と名前は、番号の並びが空のものを「無い」として次へ進む（Open Questions 3）。
- 解けた番号の面がシェルに在るかはここでは見ない（3.1）。無い面の扱いは呼ぶ側の今の処理（`for_text`・`surface_missing`・seriko の状態）が持つ（5.3）。
- 話し手の綴りが数字でない（本番では起きない・テストの手組みの合図）ときは、キャラクターの別名を引かず名前と番号だけで解く（2.6 と同じ「借りない」）。

### 読み込み

```mermaid
sequenceDiagram
    participant Loader as load_shell_target_with
    participant Fs as file system
    participant Parsers as areka-parsers
    participant AliasLoader as shell_target_alias_file
    Loader->>Fs: read surfaces.txt
    Loader->>Parsers: parse_all
    Loader->>AliasLoader: merge_shell_alias_file
    AliasLoader->>Fs: read shell_dir alias.txt
    AliasLoader->>Parsers: decode then parse_alias_file
    AliasLoader->>Parsers: prepend_aliases
    AliasLoader-->>Loader: Shell with alias.txt entries first
    Loader->>Loader: build_core then fold
```

- `alias.txt` が無い（`NotFound`）ときは何も記録せず `Shell` をそのまま返す（1.2）。
- 開けない（`NotFound` 以外の I/O の失敗）ときは `warn!`（`path`・`error`）を 1 行出し、`Shell` をそのまま返す。読み込みは失敗にしない（1.5）。記録は `records.emits()` のときだけ（採寸の読みは出さない）。
- `alias.txt` の崩れ（閉じないブレス・読めない番号）は `ShellIssue::message_in("alias.txt")` の文と `path` で、崩れの重さどおりに記録する。
- 別名は `surfaces.txt` の定義の前へ差し込むので、fold の後勝ちで同じ名前は `surfaces.txt` が勝ち、片方にしか無い名前はどちらも残る（1.6）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | `alias.txt` の別名を読む | AliasFileLoader・AliasFileParser | `merge_shell_alias_file`・`parse_alias_file` | 読み込み |
| 1.2 | 無ければ記録しない | AliasFileLoader | `NotFound` の枝 | 読み込み |
| 1.3 | 文字コードは surfaces.txt と同じ | AliasFileLoader | `decode(&bytes, DefaultEncoding::Ansi)` | 読み込み |
| 1.4 | 別名のブレスでない記述を使わない | AliasFileParser | `parse_alias_file` は別名のブレスだけを畳む | − |
| 1.5 | 開けないなら warn で続ける | AliasFileLoader | `warn!`（`path`・`error`） | 読み込み |
| 1.6 | 両方にあれば surfaces.txt が勝ち名前ごとに混ぜる | AliasFileParser（`prepend_aliases`）・AliasFold | 先頭へ差し込み＋後勝ち | 読み込み |
| 1.7 | `ghost/master/alias.txt` を開かない | AliasFileLoader | `shell_dir.join("alias.txt")` だけ | − |
| 1.8 | シェルの切替で切替先の別名 | AliasFileLoader（全部の道が `load_shell_target_with` を通る） | − | 読み込み |
| 2.1 | `sakura`→0・`kero`→1 | ShellAliasDecode | `split_scope`・`AliasOwner::Character` | − |
| 2.2 | 本体は本体の表だけ | SurfaceResolver | `resolve(actor, key)` | 解く規則 |
| 2.3 | 相方は相方の表だけ | SurfaceResolver | 同上 | 解く規則 |
| 2.4 | 同じ名前が別の番号 | SurfaceKeys・SurfaceResolver | `character_alias(character, key)` | 解く規則 |
| 2.5 | `char<N>`（N≥2） | ShellAliasDecode・SurfaceKeys | `split_scope`（2 以上だけ） | − |
| 2.6 | 別名の無いキャラクターは借りない | SurfaceResolver | 話し手の表だけを引く | 解く規則 |
| 2.7 | 同じキャラクターの同じ名前は後勝ち | AliasFold | `SurfaceKeys::insert` | − |
| 2.8 | 接頭の無い `surface.alias` を読まない | ShellAliasDecode | `dispatch_block` の今の枝 | − |
| 3.1 | 数字でも別名が先 | SurfaceResolver | 解く規則の 2 段目 | 解く規則 |
| 3.2 | 別名が無ければ番号 | SurfaceResolver | 4 段目 | 解く規則 |
| 3.3 | `-1` は常に非表示 | SurfaceResolver | 1 段目 | 解く規則 |
| 3.4 | どっとさくら本体 `\s[9]`→7 | 全体 | − | − |
| 3.5 | どっとさくら相方 `\s[13]`→11 | 全体 | − | − |
| 3.6 | どっとさくら相方 `\s[9]` は 9 のまま | SurfaceResolver | 2.6 と 3.2 | 解く規則 |
| 3.7 | emo2 相方 `\s[0]`→2100・`\s[10]`→2110 | SurfaceResolver・期待が動くテスト | − | 解く規則 |
| 3.8 | `\s[09]` は鍵 `9` に当てない | SurfaceResolver | 鍵は字面で引く | 解く規則 |
| 4.1 | `name,定義名` で面を指せる | ShellAliasDecode・SurfaceKeys | `AliasOwner::SurfaceName` | 解く規則 |
| 4.2 | どのキャラクターからも引ける | SurfaceKeys・SurfaceResolver | `surface_name(key)` | 解く規則 |
| 4.3 | キャラクターの別名が勝つ | SurfaceResolver | 2 段目が 3 段目より先 | 解く規則 |
| 4.4 | 同じ定義名は後に読んだ面 | AliasFold | `insert` の後勝ち | − |
| 4.5 | 数字の定義名は別名と同じ順 | SurfaceResolver | 3 段目が 4 段目より先 | 解く規則 |
| 4.6 | 見出しが複数の番号なら最初 | ShellAliasDecode | `first_target_id(targets)` | − |
| 5.1 | 3 つの道で同じ答え | SurfaceResolver・CallSiteWiring・TextClosure | 同じ `SurfaceKeys` から作る解決器・同じ `resolve` | − |
| 5.2 | 複数の番号は先頭 | SurfaceResolver | `ids.first()` | 解く規則 |
| 5.3 | 無い面の扱いは今のまま | CallSiteWiring | `for_text`・`surface_missing` は変えない | − |
| 5.4 | 解けない指定は今と同じく記録して飛ばす | CallSiteWiring | seriko の `error!`＋skip・`SurfaceUnresolved` | − |
| 5.5 | 決定論 | SurfaceKeys・AliasFold・AliasFileParser | `BTreeMap`・登場順・`alias.txt` が先 | − |
| 5.6 | 読み直しの出し直しは別名を通さない | CallSiteWiring（`shell_carry`）・SurfaceResolver の外 | `CueCommand::ShowSurface { id }` | − |
| 5.7 | 既定の面は番号のまま | CallSiteWiring（起動の `initial_surface_id`・`shell_carry` の既定） | 今のまま＋`ShowSurface` | − |
| 6.1 | 別名の行の注記 | CoverageDocs | − | − |
| 6.2 | `name,定義名` の行 | CoverageDocs | − | − |
| 6.3 | §8 の本 spec の節 | CoverageDocs | − | − |
| 6.4 | シェルのページの行の注記 | CoverageDocs | − | − |
| 6.5 | 本 spec の行だけ | CoverageDocs | − | − |
| 7.1 | 決定論のテストの場合 | Testing Strategy の各檻 | − | − |
| 7.2 | 別名を読まなければ落ちる | Testing Strategy（別名の無い答えと違う値を期待） | − | − |
| 7.3 | どっとさくらの実機の証跡 | RealRunCheck | MCP `sakurascript`・`dump_surface` | − |
| 7.4 | 実機の置き場は `target\` の下 | RealRunCheck | `sample-ghost-kit` の写し | − |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ShellAliasDecode | parsers | 別名のブレスの持ち主と `name` 行を読む | 2.1, 2.5, 2.8, 4.1, 4.6 | `split_scope` (P0) | State |
| AliasFileParser | parsers | `alias.txt` の別名だけを読み、`Shell` の先頭へ混ぜる | 1.1, 1.4, 1.6, 5.5 | lexer (P0) | Service |
| AliasFileLoader | emo-present | シェルのフォルダの `alias.txt` を開き、記録し、混ぜる | 1.1–1.3, 1.5, 1.7, 1.8 | AliasFileParser (P0)・charset (P0) | Service |
| SurfaceKeys・AliasFold | emo-compose | キャラクターごとの別名と面の名前を後勝ちで持つ | 2.4, 2.5, 2.7, 4.2, 4.4, 5.5 | parsers の `AliasOwner` (P0) | State |
| SurfaceResolver・SkinLookup | seriko | 面の指定を解く唯一の規則 | 2.2–2.4, 2.6, 3.1–3.3, 3.6, 3.7, 4.2, 4.3, 4.5, 5.1, 5.2 | SurfaceKeys (P0) | Service |
| CallSiteWiring | seriko・runtime・emo-present・areka | 話し手を解決器へ渡す | 5.1, 5.3, 5.4 | SurfaceResolver (P0) | − |
| TextClosure | emo-text | 文字の層の `\s` の閉包に話し手を渡す | 5.1 | なし（閉包で受ける） | Service |
| CoverageDocs | doc | 台帳と §8 | 6.1–6.5 | − | − |
| RealRunCheck | areka tests | どっとさくらの実機の証跡 | 3.4, 3.5, 7.3, 7.4 | real-run-kit (P1)・shiori-host32 の i686 の仲介 (P1) | − |

### 読み（areka-parsers）

#### ShellAliasDecode

| Field | Detail |
|-------|--------|
| Intent | 別名のブレスを持ち主つきで積み、surface ブレスの `name` 行を面の名前として積む |
| Requirements | 2.1, 2.5, 2.8, 4.1, 4.6 |

**Responsibilities & Constraints**
- 見出しが `<頭>.surface.alias` で、`split_scope("<頭>.surface.alias")` が `(n, "surface.alias")` を返すとき、そのブレスを持ち主 `AliasOwner::Character(n)` で読む。`split_scope` は bindgroup と同じ規則で、`sakura.`＝0・`kero.`＝1・`char{N}.`＝N（N は 2 以上の 10 進）、`char0.`・`char1.` は読まない。
- 接頭の無い `surface.alias` は今のまま読まない（2.8）。どれにも当たらない `*.surface.alias` は今と同じく未知のブレス。
- 振り分けの順は `descript` → `surface.alias`（捨てる）→ キャラクターの別名 → `surface.append*` → `surfaceNNN`。
- surface ブレス（`surfaceNNN`）の本体で欄 0 が `name` かつ欄 1 が空でない行ごとに、`SurfaceAlias { key: 欄 1, ids: vec![最初の番号], owner: AliasOwner::SurfaceName }` を、その面の `DefRef::Surface` の直後に `DefRef::Alias` として積む。最初の番号は見出しの記述子の並びで最初の `Single(n)` の n か `Range { start, .. }` の start（除外の記述子は数えない）。そういう記述子が無ければ積まない（見出しの記述子が 1 つも無いブレスは今も積まない）。
- 1 つのブレスに `name` 行が 2 つ以上あれば全部積む（後勝ちは畳む側）。

**Contracts**: State [x]

```rust
/// 別名の持ち主（キャラクターの番号か、surface ブレスの name）。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasOwner {
    /// `sakura.`＝0・`kero.`＝1・`char<N>.`＝N の別名のブレス。
    Character(u32),
    /// surface ブレスの `name,定義名`（どのキャラクターからも引ける）。
    SurfaceName,
}

pub struct SurfaceAlias {
    pub key: AliasKey,
    pub ids: Vec<u32>,
    pub owner: AliasOwner,
}

impl ShellIssue {
    /// 崩れの文（`file` は崩れの出たファイルの名前）。
    pub fn message_in(&self, file: &str) -> String;
    /// `message_in("surfaces.txt")`。
    pub fn message(&self) -> String;
}
```

- Invariants: `Shell.definitions` の `DefRef::Alias(i)` はどれも `Shell.aliases[i]` を指す。`SurfaceName` の `ids` は要素が 1 つ。

**Implementation Notes**
- `split_scope` は `package/resolve_bind.rs` の今の関数をそのまま使う（同じ crate の bindgroup と接頭の規則を 1 つに保つ）。
- ukadoc の URL の行（`// ukadoc: https://…`）は `name` の読みの所に裸で書く（台帳の検査が字面で読む）。

#### AliasFileParser

| Field | Detail |
|-------|--------|
| Intent | `alias.txt` の文面から別名のブレスだけを読み、`Shell` の先頭へ差し込む |
| Requirements | 1.1, 1.4, 1.6, 5.5 |

**Responsibilities & Constraints**
- `parse_alias_file` は `lex` の結果のうち、`ShellAliasDecode` と同じ見分けでキャラクターの別名のブレスだけを畳む。surface ブレス・append・descript・その他は読まない（1.4）。`name` 行も読まない（`alias.txt` に surface ブレスは無い扱い）。
- 字句の段の崩れ（閉じない・閉じ直し・余った `}`）と読めない番号は `issues` に登場順で返す。記録は出さない（純関数）。
- `prepend_aliases` は渡された別名を `Shell.aliases` の先頭に置き、`definitions` の先頭に `DefRef::Alias(0..n)` を置き、元の `DefRef::Alias(i)` を `i + n` に付け直す。ほかの `DefRef` は変えない。

**Contracts**: Service [x]

```rust
/// alias.txt の読みの結果。
#[derive(Clone, Debug, PartialEq)]
pub struct AliasFile {
    /// キャラクターの別名（書いた順・同じ鍵も全部）。
    pub aliases: Vec<SurfaceAlias>,
    /// 崩れ（登場順）。記録は読み込む側が出す。
    pub issues: Vec<ShellIssue>,
}

/// デコード済みの alias.txt の文面から別名のブレスだけを読む（失敗しない・決定論）。
pub fn parse_alias_file(input: &str) -> AliasFile;

impl Shell {
    /// `aliases` を今の別名と定義の前へ差し込む（後勝ちの畳みで今の定義が勝つ）。
    pub fn prepend_aliases(&mut self, aliases: Vec<SurfaceAlias>);
}
```

- Postconditions: `prepend_aliases` の後も `DefRef::Alias(i)` はどれも範囲の中。空の `aliases` では `Shell` は変わらない。

#### AliasFileLoader（areka-emo-present・`shell_target_alias_file.rs`）

| Field | Detail |
|-------|--------|
| Intent | シェルのフォルダ直下の `alias.txt` を読み、記録し、`Shell` に混ぜる |
| Requirements | 1.1, 1.2, 1.3, 1.5, 1.7, 1.8 |

**Responsibilities & Constraints**
- 開くのは `shell_dir.join("alias.txt")` の 1 つだけ。ゴーストのフォルダは見ない（1.7）。
- 文字は `decode(&bytes, DefaultEncoding::Ansi)`（`charset,<名前>` 行と BOM に従い、無ければ Shift_JIS＝`surfaces.txt` と同じ・1.3）。`decode` は失敗しない（読めないバイトは置き換わる）ので、「文字を読めない」は起きず、1.5 の対象は開けない場合になる（Open Questions 4）。
- 呼ぶのは `load_shell_target_with` の `parse_all` の直後の 1 回。起動・シェルの切替・採寸・`offline_dump` が全部通る（1.8）。

**Contracts**: Service [x]

```rust
/// シェルのフォルダの alias.txt の別名を shell の先頭へ混ぜて返す。無い・開けないときは shell のまま。
pub(super) fn merge_shell_alias_file(shell_dir: &Path, shell: Shell, records: LoadRecords) -> Shell;
```

- 記録（`records.emits()` のときだけ・宛先は既定の target）:
  - 開けない: `warn!(path = %path.display(), error = %error, "shell: alias.txt が読めないので surfaces.txt の別名だけで続ける")`。
  - 崩れ: 重さが `ERROR` なら `error!`、それ以外は `warn!` で `issue.message_in("alias.txt")` と `path`。
- 無い（`NotFound`）は記録しない（1.2）。

### 表（areka-emo-compose）

#### SurfaceKeys・AliasFold

| Field | Detail |
|-------|--------|
| Intent | 面の指定に使う名前の表を、キャラクターごとの別名と面の名前に分けて持つ |
| Requirements | 2.4, 2.5, 2.7, 4.2, 4.4, 5.5 |

**Responsibilities & Constraints**
- `AliasMap(pub SurfaceKeys)` が唯一の表。fold が `DefRef::Alias` を登場順に `insert` し、同じ持ち主の同じ鍵は後勝ち（2.7・4.4）。番号の並びは書いたまま（並べ替え・重複の除去をしない）。
- 解く規則は持たない（引き当ての 2 つの getter だけ）。規則は `SurfaceResolver` の 1 か所。
- `From<BTreeMap<String, Vec<u32>>>` は「全キャラクター共通の名前の表だけ」を作る。`SurfaceResolver::new(aliases)` と `SkinFacts::new(aliases, …)` の今の呼び手（テストの支え）はこの意味で今と同じ答えを得る。

**Contracts**: State [x]

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceKeys {
    characters: BTreeMap<u32, BTreeMap<String, Vec<u32>>>,
    names: BTreeMap<String, Vec<u32>>,
}

impl SurfaceKeys {
    /// そのキャラクターの別名（無ければ None）。
    pub fn character_alias(&self, character: u32, key: &str) -> Option<&[u32]>;
    /// surface ブレスの name（無ければ None）。
    pub fn surface_name(&self, key: &str) -> Option<&[u32]>;
    /// 後勝ちで載せる。知らない持ち主は載せず false。
    pub fn insert(&mut self, owner: AliasOwner, key: String, ids: Vec<u32>) -> bool;
    pub fn is_empty(&self) -> bool;
}

impl From<BTreeMap<String, Vec<u32>>> for SurfaceKeys { /* names だけ */ }

impl EmoWorld {
    pub fn alias_snapshot(&self) -> SurfaceKeys;
    /// そのキャラクターの別名（未解決は warn!＋None）。
    pub fn resolve_alias(&self, character: u32, key: &str) -> Option<&[u32]>;
}
```

**Implementation Notes**
- `AliasMap` の名前は残す（ukadoc は `name` を「surface.aliasブレスと同様に扱われ」と書くので、名前を同じ表に置くのは正典の読みに沿う）。`world.rs` の注記を「キャラクターごとの別名と面の名前」に改める。
- `fold_alias` は `insert` が false のとき（`#[non_exhaustive]` の知らない持ち主）`records.emits()` なら `warn!` で飛ばす（未知の `DefRef` と同じ扱い）。

### 解き（areka-seriko）

#### SurfaceResolver・SkinLookup

| Field | Detail |
|-------|--------|
| Intent | 話し手と面の指定から面を決める唯一の規則 |
| Requirements | 2.2–2.4, 2.6, 3.1–3.3, 3.6, 3.7, 4.2, 4.3, 4.5, 5.1, 5.2 |

**Responsibilities & Constraints**
- 規則は System Flows の「面の指定を解く規則」のとおり。話し手のキャラクターの番号は `actor.as_str().parse::<u32>()`（strict の `judge` と同じ読み）。
- 純粋・副作用なし・同じ入力に同じ答え（5.5）。記録は呼び手。
- スコープを受け取らない `resolve(key)` は残さない（キャラクターごとの表では答えが決まらない口を残さない）。

**Contracts**: Service [x]

```rust
impl SurfaceResolver {
    /// 全キャラクター共通の名前の表から作る（形は今のまま）。
    pub fn new(aliases: BTreeMap<String, Vec<u32>>) -> Self;
    /// キャラクターごとの別名と面の名前から作る（本番の作り方）。
    pub fn from_keys(keys: SurfaceKeys) -> Self;
    /// 話し手 actor の `\s[key]` を解く。
    pub fn resolve(&self, actor: &ActorKey, key: &str) -> SurfaceTarget;
}

pub trait SkinLookup {
    /// スコープ scope の `\s[key]` を、再生と同じ解決器で解いた結果。
    fn resolve_surface(&self, scope: u32, key: &str) -> SurfaceTarget;
    fn shell_has(&self, scope: u32, surface_id: u32) -> Option<bool>;
    fn balloon_has(&self, scope: u32, balloon_id: u32) -> Option<bool>;
}

impl SkinFacts {
    pub fn new(aliases: BTreeMap<String, Vec<u32>>, shells: BTreeMap<u32, BTreeSet<u32>>, balloons: BTreeMap<u32, BTreeSet<u32>>) -> Self;
    pub fn from_keys(keys: SurfaceKeys, shells: BTreeMap<u32, BTreeSet<u32>>, balloons: BTreeMap<u32, BTreeSet<u32>>) -> Self;
    pub fn with_shells(&self, keys: SurfaceKeys, shells: BTreeMap<u32, BTreeSet<u32>>) -> Self;
}
```

- `SkinFacts` の `resolve_surface(scope, key)` は `resolver.resolve(&ActorKey::from(scope.to_string()), key)`（合図の話し手と同じ綴りを作る `compile.rs` と同じ変換）。`surface_missing(facts, scope, key)` は `facts.resolve_surface(scope, key)` を呼ぶ。
- `SkinLookup` に既定の実装つきの口は足さない。スコープを渡し忘れた実装が黙って共通の答えを返す道を作らないため、引数を変えて実装を全部コンパイルで直させる（実装は本番 1・テスト 1）。

### 呼ぶ所（CallSiteWiring）

| 道 | 所 | 変更 |
|---|---|---|
| 再生 | seriko `actor.rs` 791 | `resolver.resolve(&cue.actor, key)` |
| seriko の文字の行き先 | seriko `looper_trigger.rs` 202 | `resolver.resolve(scope, key)`（`scope` は `&cue.actor`） |
| 文字の層 | runtime `shell_box_assets.rs` の `hand_to` の閉包 | `move \|actor, key\| resolve_for_text(&resolver, &surface_ids, actor, key)` |
| strict | seriko `actor.rs` の `judge` → `surface_missing(facts, scope, key)` | 変えない（`SkinLookup` の引数でスコープが届く） |
| `check_script` | areka `mcp/check_script_judge.rs` 72 | 変えない（同上） |
| 読み直しの出し直し | runtime `shell_carry.rs` の `emit_shows` | `CueCommand::ShowSurface { id }` を送る（別名を通さない。seriko・文字の層・strict は番号をそのまま使う） |
| 材料 | runtime `assets.rs`・`skin_facts_copy.rs`・emo-present `presenter/snapshot.rs` | `alias_snapshot()` の `SurfaceKeys` を `from_keys`・`SkinFacts::from_keys`・`with_shells` へ |

- 3 つの道の解決器は、どれも同じシェルの `alias_snapshot()`（同じ `SurfaceKeys`）から作り、同じ `resolve` を呼ぶ（5.1）。`resolve_for_text` は今のまま「面の表に無い番号は解けない」にする（5.3）。

### 文字の層（TextClosure・areka-emo-text）

| Field | Detail |
|-------|--------|
| Intent | `\s` の閉包へ合図の話し手を渡す |
| Requirements | 5.1 |

**Contracts**: Service [x]

```rust
/// `\s` の鍵を、話し手のキャラクターの別名で今のシェルに解く閉包（結線が渡す）。
pub type SurfaceKeyResolver = Box<dyn Fn(&ActorKey, SurfaceRef<'_>) -> SurfaceKeyOutcome>;

/// 閉包へ渡す面の指定（台本の `\s` の鍵か、解いた後の番号）。
pub enum SurfaceRef<'a> {
    Key(&'a str),
    Id(u32),
}

pub(crate) fn advance_state(
    state: &mut TextLayerState,
    resolve: Option<&dyn Fn(&ActorKey, SurfaceRef<'_>) -> SurfaceKeyOutcome>,
    cue: &TalkCue,
) -> bool;
```

- `advance_state` は `Emote { key }` で `resolve(&cue.actor, SurfaceRef::Key(key))`、`ShowSurface { id }` で `resolve(&cue.actor, SurfaceRef::Id(id))` を呼ぶ。空回し（`TalkLookahead` の `install`・`reinstall`・`rehearse`）も同じ型を受け、同じ `advance_state` を通る。文字の層は seriko の型を名指ししないまま。
- 触るのは型の 1 行と `SurfaceRef`・`actor.rs` 426 行目と `state.rs` 610 行目の種類の並び・`lookahead.rs` の 6 行・テストの閉包の引数だけで、描画・箱・スクロールには触れない。

### 文書（CoverageDocs）

- 別名の行（`entry."ukadoc:descript_shell_surfaces:_2a_2c_5b_2a_5d:1"`）: 注記の ⑵（本体側の綴りが無い）・⑶（`alias.txt` を読む道が無い）と、それを受ける「⑵ と ⑶ はどちらも記録を残さない」の段を外す。⑴（先頭固定）は残す。今の読み手・表・解く口の名前（`AliasOwner`・`SurfaceKeys`・`SurfaceResolver::resolve`）に書き直す。状態は ⑴ が残るので変えない。
- `name,定義名` の行（`entry."ukadoc:descript_shell_surfaces:name_2c_5b9a_7fa9_540d:1"`）: 状態を満たした状態へ、担当 spec を `ghost-alias-file` に、注記に §8 の決め（キャラクターの別名が勝つ・後勝ち・数字の定義名・見出しの最初の番号）を書く。
- シェルのページの行（8257 行目）: 注記から `alias.txt` を「読む経路が無い」ものの並びから外す。状態は変えない。
- §8: 新しい節「シェルの面の別名（正典は数字の別名の順・キャラクターの分け方・alias.txt と surfaces.txt の重なり・name の細目に沈黙）」を足し、下の表の行を置く。ほかの spec の行・節は触らない（6.5）。

| 項目 | 裁量 | 根拠 |
|---|---|---|
| 数字の指定と数字の別名 | 別名が先。番号の面がシェルに在っても別名の番号を出す | SSP/2.9.38 の測り（emo `\0\s[0]`→152・`\1\s[0]`→2100） |
| 別名の表 | キャラクターごと。別名を持たないキャラクターは他のキャラクターの別名を借りない | SSP の測り（emo `\0\s[10]`→10・`\1\s[1]`→2201、どっとさくら `\1\s[9]` は surface not found） |
| `alias.txt` | シェルのフォルダ直下のものを読む | SSP の測り（どっとさくら `\0\s[9]`→7・`\1\s[13]`→11） |
| `alias.txt` と `surfaces.txt` | 名前ごとに混ぜ、同じキャラクターの同じ名前は `surfaces.txt` が勝つ | 正典が `alias.txt` を旧仕様とする・検体が無い |
| `alias.txt` が開けない | `warn!` を残して `surfaces.txt` の別名だけで続ける（`surfaces.txt` は開けないと `error!` で失敗） | 旧仕様の補いのファイルでシェルを止めない |
| `alias.txt` の読めないバイト | `surfaces.txt` と同じく置き換えて読み、記録しない | `charset::decode` は失敗しない・`surfaces.txt` と同じ決まり（1.3） |
| `name,定義名` | どのキャラクターからも引ける。キャラクターの別名が勝つ。同じ定義名は後に読んだ面。数字の定義名は数字の別名と同じ順。見出しが複数の番号なら最初の番号（除外は数えない） | 正典は「surface.aliasブレスと同様に扱われ」とだけ書く・検体が無い |
| 鍵が `-1` の別名 | 見ない。`\s[-1]` は常に非表示 | SSP で `\s[-1]` が非表示・鍵 `-1` の検体は無い |
| 番号の並びが空の別名・名前 | 無いものとして次へ進む | 今の「空は解けない」を数字の指定へ広げる読み・検体が無い |
| 頭に 0 を付けた数字（`\s[09]`） | 別名の鍵は字面で引くので、鍵 `9` の別名に当てない。番号 9 として解く | SSP/2.9.38 で、どっとさくらの `\0\s[09]` は別名 `9→7` に当たらず「surface not found (09)」 |
| 既定の面（起動・読み直しで既定へ戻すとき） | 別名を通さず番号のまま出す | SSP は測れなかった（えも？ の起動の台本が `\1\s[10]` で始まり、既定の面が見える間が無い） |
| 読み直しの出し直し | 前に出ていた面の番号を別名を通さずに出す（`ShowSurface`） | 出し直しの意味は「前と同じ面」で台本の `\s` ではない |

### 実機の確かめ（RealRunCheck）

- `crates/areka/tests/dot_sakura_alias_real_run.rs`: `real-run-kit` の `Launch::Sample { name: "dot_sakura", balloon: Some("bottle") }` で 1 回起こす（検体の写しは `sample-ghost-kit` がワークツリーの `target\` の下に作る・7.4）。起動のトークが終わってから MCP `sakurascript` で `\0\s[9]\1\s[13]\e` を流し、`dump_surface`（scope 0・scope 1）の答えの面の番号が 7・11 であることを確かめ、その答えの文を証跡として残す（7.3）。華和梨は 32 ビットなので仲介（i686）は `real-run-kit` が用意する。
- 判定の分岐が見えるよう、`RUST_LOG` を seriko の面の切り替えの記録の水準まで開ける。

## Data Models

### Domain Model

- 別名の持ち主: キャラクターの番号（0・1・2 以上）か、面の名前（全キャラクター）。
- `SurfaceKeys`: キャラクターの番号 → 鍵 → 番号の並び、と、鍵 → 番号の並び（面の名前）。鍵は不透明な文字列（数字も名前も同じ扱い）。
- 畳みの順: `alias.txt` の別名（書いた順）→ `surfaces.txt` の定義（書いた順・別名と面の名前を含む）。同じ持ち主の同じ鍵は後勝ち。

### Logical Data Model

| 型 | 欄 | 不変条件 |
|---|---|---|
| `SurfaceAlias` | `key: AliasKey`・`ids: Vec<u32>`・`owner: AliasOwner` | `SurfaceName` なら `ids` は 1 つ |
| `AliasOwner` | `Character(u32)`・`SurfaceName` | `Character` の番号は 0・1・2 以上（`char0`・`char1` は作らない） |
| `SurfaceKeys` | `characters: BTreeMap<u32, BTreeMap<String, Vec<u32>>>`・`names: BTreeMap<String, Vec<u32>>` | 並びは鍵の順（決定論） |

## Error Handling

| 事象 | 扱い | 記録 |
|---|---|---|
| `alias.txt` が無い | `surfaces.txt` の別名だけで続ける | なし（1.2） |
| `alias.txt` が開けない | 同上 | `warn!`（`path`・`error`）（1.5） |
| `alias.txt` の崩れ | 読めた別名は使う | 崩れの重さどおり・`message_in("alias.txt")`・`path` |
| 解けない指定 | 今のまま（seriko は `error!`＋skip・文字の層は `Unresolved`・strict は `SurfaceUnresolved`） | 今のまま（5.4） |
| 解けた番号の面が無い | 今のまま（表示は変えず・strict は `SurfaceAbsent`） | 今のまま（5.3） |
| 知らない持ち主（将来の `AliasOwner`） | 載せない | fold の `warn!` |

採寸の読み（`LoadRecords::Quiet`）は `alias.txt` の記録を出さない（今の読み込みの記録と同じ）。

## Testing Strategy

どの檻も、別名を読まなかったときの答え（番号のまま・解けない）と違う値を期待する（7.2）。

### Unit Tests

- **parsers `decode_tests_alias_tests.rs`**: `sakura.`→`Character(0)`・`kero.`→`Character(1)`・`char2.`→`Character(2)`、`char0.`・`char1.`・接頭の無い `surface.alias` は積まない（2.1・2.5・2.8）。surface ブレスの `name,通常` が `SurfaceName` で見出しの番号を持つ。`surface10,20` と `surface0-5` の `name` は 10・0（4.6）。`surface.append` の `name` は積まない。
- **parsers `alias_file_tests.rs`**: `alias.txt` の文面の surface ブレスは読まない（1.4）。崩れが `issues` に出る。`prepend_aliases` の後、定義の流れの先頭に差し込んだ別名があり、元の `DefRef::Alias` が指す別名が変わらない。
- **emo-compose `fold_tests.rs`**: 本体と相方で同じ鍵が別の番号（2.4）。同じキャラクターの同じ鍵は後勝ち（2.7）。`prepend_aliases` で `alias.txt` を先に置いたとき、同じ鍵は `surfaces.txt` が勝ち、片方だけの鍵は両方残る（1.6）。同じ定義名の 2 つの面は後の面（4.4）。同じ入力から 2 回畳んだ表が等しい（5.5）。
- **seriko `resolve.rs`**: 規則の 5 段を 1 つずつ。面 0 を指す番号の指定でも本体の別名 `0,[152]` があれば 152（3.1）。別名の無い数字は番号（3.2）。鍵 `-1` の別名があっても `-1` は `Hide`（3.3）。相方だけの鍵を本体で引くと番号か `Unresolved`（2.6）。キャラクターの別名が名前に勝つ（4.3）。数字の名前は番号に勝つ（4.5）。並びの先頭（5.2）。並びが空の別名は次へ進む。数字でない話し手は名前と番号だけ。emo2 の本物の表で、相方の `0`→2100・`10`→2110・`通常`→2100、本体の `0`→0・`通常`→`Unresolved`（3.7）。
- **emo-text `lookahead_tests.rs`**: 話し手ごとに違う答えを返す閉包で、`\0\s[x]` と `\1\s[x]` が別の行き先へ進む（閉包に `cue.actor` が届く・5.1）。

### Integration Tests

- **emo-present `shell_target_alias_file_tests.rs`**（検体 `crates/areka-emo-present/tests/fixtures/alias-file/` の `alias-only`・`both`・`ghost-level`）: `alias.txt` だけに別名があるシェルで本体 `9`→7・相方 `13`→11（1.1）。両方にあるシェルで同じ鍵は `surfaces.txt`、片方だけの鍵は両方（1.6）。`alias.txt` が無いシェルで `alias.txt` の記録が 0 行（1.2）。`ghost/master/alias.txt` だけがある木で、シェルの別名に入らない（1.7）。Shift_JIS の日本語の鍵と `charset,UTF-8` の鍵が読める（1.3）。`alias.txt` がフォルダ（開けない）の写しをワークツリーの `target\` の下に作り、`warn!` 1 行に `path` が載り、読み込みが成功し `surfaces.txt` の別名が効く（1.5）。別のシェルのフォルダを読み直すと、そのシェルの `alias.txt` の別名になる（1.8）。
- **runtime `assets_alias_tests.rs`**（本物の検体 dot_sakura・emo2 を `build_shell_assets` に通す）: 同じ（話し手・指定）の組の表について、`ShellAssets::resolver.resolve`・`ShellBoxAssets::hand_to` と同じ `resolve_for_text`・`SkinFacts`（`skin_facts_copy` と同じ作り方）の `surface_missing` が同じ答え（面・非表示・解けない・無い面）になる（5.1）。dot_sakura の本体 `9`→7・相方 `13`→11・相方 `9`→面 9（無い面・strict は `SurfaceAbsent`）（3.4〜3.6・5.3）。emo2 の相方 `0`→2100・`10`→2110（3.7）。解けない名前は 3 つとも解けない（5.4）。
- **areka `check_script`**: 既存の `check_script_tests.rs` は名前の表（全キャラクター共通）のまま通る。`assets_alias_tests.rs` の `SkinFacts` の比べが `check_script` と同じ関数（`surface_missing`）を通る。

### 読み直しの出し直し

- **runtime `shell_carry_tests.rs`**: `emit_shows` が `ShowSurface { id }` を送る。
- **runtime の結線のテスト**（`assets_alias_tests.rs` か `runtime_tests/shell_carry_tests.rs`）: emo2 の相方が既定の面 10 のときにシェルを読み直すと、相方は面 10 のまま（今の `Emote` のままなら別名で 2110 になって赤）。
- **seriko**: `ShowSurface { id }` は別名を通さない（別名 `10,[2110]` のある表で `ShowSurface { id: 10 }` が面 10）。strict は無い面を `SurfaceAbsent` にする。
- **emo-text `lookahead_tests.rs`**: `ShowSurface` が `SurfaceRef::Id` で閉包へ届く。

### 期待が動くテスト（research.md 6.2 の 3）

| ファイル:行 | テスト | 今 → 後 |
|---|---|---|
| `crates/areka-seriko/tests/regression.rs` 127〜151 | `emo2_alias_single_and_multi_classification` | 本体の `通常` の `Show{0,2100}` が消え、`[Show{1,2106}]` だけ |
| `crates/areka-seriko/tests/regression.rs` 171〜207 | `cue_sequence_emits_expected` | 本体の `静観` が消え、相方の `10` が `Show{1,10}` → `Show{1,2110}` |
| `crates/areka-seriko/src/resolve.rs` 227〜257 | `resolves_with_real_emo2_snapshot` | 話し手つきに。相方 `0` は 0 → 2100、本体の名前は解けない |
| `crates/areka-runtime/src/assets_tests.rs` 117〜131 | `build_boot_assets_from_emo2_fixture` | `通常`・`静観` は話し手 `1` で同じ値（本体なら解けない） |
| `crates/areka/src/runtime_tests/spine_conformance_script.rs` 762〜767 | 撫での段の `expected_display`（`spine_conformance_lap_tests.rs` 503 が使う） | `\1\s[10]` の `surface:10` → `surface:2110`（注記 729・760〜761・lap_tests 19〜20・635 も） |

値は変わらないが前提が外れるもの: `crates/areka-seriko/tests/regression.rs` 31 `idempotent_repeat_surface_no_reemit`（本体の `通常` が解けずに飛ぶので、別名の収束を確かめていない）→ その合図を相方へ移す。`crates/areka-emo-compose/src/world.rs` 441 `alias_snapshot_matches_resolve_alias` → キャラクターごとに比べる形に。

話し手 `1`／スコープ 1 を渡す直しだけで期待は同じもの: `world_quiet_tests.rs` 129・`shell_box_assets_tests.rs`・`skin_facts_copy_tests.rs` 121〜137・`actor_replace_tests.rs`（`tiny_resolver` は名前の表なので直し不要）。emo2 を起こす切替のテスト（`shell_balloon_switch_session_*`）と実機のテスト（`stay_on_top_real_run.rs` ほか）は窓の大きさ・順・数だけを見るので動かない（相方の面 2110 は 10 と同じ 336x400）。

### E2E（実機）

- `crates/areka/tests/dot_sakura_alias_real_run.rs`（上の RealRunCheck）: どっとさくらで本体 `\s[9]`→面 7・相方 `\s[13]`→面 11（3.4・3.5・7.3・7.4）。

## Migration Strategy

- 公開の型が変わる所（`SurfaceAlias` の欄・`alias_snapshot()` の型・`resolve` と `resolve_surface` の引数・`SurfaceKeyResolver`）はコンパイルが呼び手を全部示す。段に分けず、1 つの変更の中で呼び手を直す（どの段でも 3 つの道の答えが食い違わない）。
- 同じウェーブで重なるファイルは、2026-11-28 に相手の 3 つのセッションと合意した（どちらが先に着地してもよく、後に着地する側が取り込んで型を合わせる。相手は本 spec の行を直さない）。
  - `balloon-text-visual-tree`: emo-text の `actor.rs` の `SurfaceKeyResolver` と `lookahead.rs`（と `lookahead*_tests.rs`・`actor_lookahead_shapes_tests.rs`）を動かさない・消さない・移さない。`actor.rs`・`actor_test_support.rs`・`actor_box_tests.rs`・`tests/box_attach_test.rs` は別の行を触る見込み（隣の行の取り込みは要る）。着地は本 spec が先の見込み。
  - `draw-methods-blend`: `log_firing_tests.rs` は 216〜223 行目だけを直し、264 行目の前後は触らない（行の位置がずれるだけ）。設計の結果、emo-compose の `lib.rs` の再公開の 1 行に `CompositeRule` を、parsers の `shell/mod.rs` の 75 行目の再公開の 1 行に `D2D_ELEMENT_WORDS` を足す（本 spec の足す行とは別の行・`pub use world::{…}` の行と `decode.rs`・`model.rs` には触れない）。
  - `extent-element-offset`: `plan_test_support.rs` に触らない。外形のテストは `FoldSnapshot`・`snapshot_world` を使わない（0 件）。
  - 後に着地する側の取り込みは、タスクの最後に独立の 1 つとして置く（取り込み・型合わせ・相手のテストを含む全体の確かめ）。

## Open Questions

1. **同じウェーブとの重なり**（2026-11-28 に合意済み・Migration Strategy）: 本設計は emo-text の `src/actor.rs`（204 行目の型の 1 行）・`src/lookahead.rs`・テストの閉包 6 ファイルと、emo-compose の `log_firing_tests.rs`（264 行目の 1 行）・`plan_test_support.rs`（`FoldSnapshot` の型の 1 行）に触る。`actor.rs` は `balloon-text-visual-tree` の席、`log_firing_tests.rs` は `draw-methods-blend` の触るファイル、`plan_test_support.rs` は `extent-element-offset` が触らないと約束したファイル。**仮定**: 本質の形（閉包に話し手を渡す・表を 1 つの型にする）で入れ、進行役が相手のセッションと着地の順（先に着いた方の上に乗せ直す）を決める。相手の着地を待つ場合も、本 spec の中で 5.1 を満たす（先送りの 2 段にはしない）。
2. **`resolve_alias` の口**（確定）: 本番の呼び手は無く、テストだけが使う。**決め**: `resolve_alias(character, key)`（そのキャラクターの別名だけ・未解決は `warn!`）に変えて残す。消す案は `log_firing_tests.rs` のテストを丸ごと消すことになり、重なりが大きくなる。
3. **番号の並びが空の別名（`5,[]`）**（確定・設計の討議の議題 3）: 正典も SSP の測りも無い。**決め**: 「無いもの」として次の段へ進む（数字の指定なら番号、名前なら面の名前か解けない）。今の「名前の空の別名は解けない」とは答えが同じ。
4. **「文字を読めない」（1.5）**（確定・要件 1.5・7.1・6.3 を合わせた）: `charset::decode` は読めないバイトを置き換えて必ず文字列を返すので、文字コードの失敗は起きない。**決め**: 1.5 は開けない（I/O の失敗）だけを `warn!` にし、文字の置き換えは `surfaces.txt` と同じく記録しない（1.3 の「同じ決まり」）。
5. **既定の面への別名**（確定・設計の討議の議題 2）: SSP で測ろうとしたが、えも？ の起動の台本が `\1\s[10]` で始まるので既定の面が見える間が無く、測れなかった。**決め**: 範囲外（Non-Goals）のまま。emo2 の相方の既定の面は番号 10 のまま起動し、台本の `\1\s[10]` からは 2110 になる。
6. **読み直しの出し直し**（確定・設計の討議の議題 1・検証の指摘 1）: `shell_carry::emit_shows` は解いた後の番号を台本と同じ `Emote` で送っていたので、新しい規則では別名をもう一度通る（emo2 の相方の既定の面 10 が読み直しで 2110 になる）。**決め**: dola の合図に `ShowSurface { id }` を足し、出し直しはそれで送る。seriko・文字の層・strict は番号をそのまま使う。
7. **頭に 0 を付けた数字**（確定・設計の討議の議題 4）: SSP/2.9.38 でどっとさくらの `\0\s[09]` は別名 `9→7` に当たらなかった。**決め**: 別名の鍵は字面で引く（`09` は鍵 `9` に当たらず、番号 9 として解く）。
