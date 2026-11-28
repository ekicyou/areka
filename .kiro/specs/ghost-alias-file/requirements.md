# Requirements Document

## Project Description (Input)

- **困っている人**: 古い作りのシェルを使うゴーストの利用者。古いシェルは面の番号の付け替え（別名）を、シェルのフォルダの `alias.txt` か `surfaces.txt` の `sakura.surface.alias` に書く。台本が別名の番号や名前で面を指すと、SSP は別名どおりの面を出すが、areka は違う面を出すか、面を出さない。
- **今の状態**: areka は `surfaces.txt` の 1 つだけを読み、別名のブレスは相方の綴り `kero.surface.alias` だけを読む。`sakura.surface.alias` は知らないブレスとして黙って落ち、`alias.txt` を開く所はどこにも無い。別名の表は 1 つで、本体と相方が同じ表を引く。面の指定は先に数字として読み、数字なら別名を見ずにその番号を返す。surface ブレスの `name,定義名` も読まない。検体のどっとさくら（`vendors/sample_ghost/dot_sakura.nar`）のシェル 3 つは、どれも `alias.txt` で持っていない面の番号を持っている面へ付け替える（本体 `9→7`・`21→6`・`23→6`・`26→20`・`44→0`、相方 `13→11`・`110→10`・`111→11`・`112→12`）＝台本の `\s[9]` で SSP は面 7 を出し、areka は無い面 9 を探す見込み。
- **変えたいこと**: シェルのフォルダの `alias.txt` を読み、`surfaces.txt` の別名のブレスと同じに扱う。`sakura.surface.alias` を読み、本体の面の指定は本体の表、相方は相方の表で解く。数字の別名と番号のどちらを先に引くかを SSP と同じにする。surface ブレスの `name,定義名` を同じ表に載せる。決定論のテストで固定し、どっとさくらで `\s[9]` が面 7 になることを実機で確かめる。

## Introduction

本 spec は、シェルの面の別名（ukadoc の `sakura.surface.alias`・`kero.surface.alias` と旧仕様の `alias.txt`、surface ブレスの `name,定義名`）を正典どおりに読み、台本の面の指定（`\s[…]`）をキャラクターごとの別名で解くための要件を定める。

正典（ukadoc・2026-11-28 に MCP で引き直した字面）:

- 「シェル」（https://ukatech.shillest.net/ukadoc-spec/manual_shell.html）: 「alias.txt 旧仕様。sakura(kero).aliasブレスを記述するためのテキストファイル。現在はsurfaces.txtに機能が統合されている。」
- 「\s[ID番号]」（https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#s-ID）: 「surfaces.txtのsurface.aliasまたはnameで定義された文字列をIDの代わりに使用できる。」
- 「name,定義名」（2.8.24・https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#name）: 「サーフェスの名前。surface.aliasブレスと同様に扱われ、\s[]タグでIDの代わりに使用できる。」
- 「alias.txt」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#caption_aliastxt）: 「現在では記述はsurfaces.txtに統合されているが、CROW・SSP共に互換性が保たれているため、別途alias.txtを用意する事も可能である。」
- 「*,[*]」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#star）: 「1,[1,11,21]などとカンマ区切りで複数のサーフェスを指定することもでき、この場合\s[1]で1,11,21からランダムで選ばれる。」＝数字の名前の別名が番号の指定に効く例（SSP の測りの「別名が先」と同じ読み）。
- 「surface.aliasブレス記述例」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_surface.aliasbrace）: 「相方側の設定はkero.surface.alias、char*.surface.alias（char*はSSPのみ）と書き変える」。記述例は `sakura.surface.alias`。＝綴りは `sakura.`・`kero.`・`char*.` の 3 つで、接頭の無い `surface.alias` は綴りとして書いていない。

正典に書いていない点のうち、数字の別名と番号の順・キャラクターごとの表・`alias.txt` を読むことは 2026-11-28 に SSP/2.9.38 で測って決めた（research.md 8 節）。検体が無く測れない点（`alias.txt` と `surfaces.txt` の両方にあるときの勝ち負け・`name,定義名` の細目・鍵が `-1` の別名）は、areka の決めとして §8 に記す。

## Boundary Context

- **In scope**:
  - シェルのフォルダ直下の `alias.txt` の読み（中身は `surfaces.txt` の別名のブレスと同じ書き方）。
  - `sakura.surface.alias`（本体）・`kero.surface.alias`（相方）の読みと、キャラクターごとの別名の表。
  - 別名の名前が数字のときの扱い（番号との順）。
  - surface ブレスの `name,定義名` を面の指定の名前として使えること。
  - 台本の面の指定を、再生・文字の層の `\s` の判定・台本の検査（MCP の `check_script`）のどれでも同じ答えに解くこと。
  - 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の別名の行の注記（`*,[*]` の行）と `name,定義名` の行、`doc/COMPAT_ARCHITECTURE.md` §8 の行。
  - 決定論のテストと、どっとさくらでの実機の確かめ。
- **Out of scope**:
  - ゴーストのフォルダの `ghost/master/alias.txt`（MAKOTO の `makoto,別名.dll` の付け替え）。担当は `makoto-dll-host`。置き場所も中身も違う別のファイルで、本 spec は開かない。
  - 番号を複数書いた別名で、毎回どれかを選ぶこと（正典は選ぶと定めるが、今の「並びの先頭を返す」決めを変えない）。
  - SSP 専用の分けた surfaces のファイル（`surfaces**.txt`）を読むこと。持ち主が無いので `shell-surfaces-split-files` として起票した（2026-11-28）。
  - 3 人目からのキャラクターの窓を出すこと（`extra-character-windows` の持ち場）。本 spec は 3 人目からのキャラクターの別名の表を持つところまで。
  - 面の絵の読み方・合成の決まり・面の切り替えの見え方。
  - 台本が無い面を指したときに既定の面を出すこと（`seriko-missing-surface-default` の持ち場）。
- **Adjacent expectations**:
  - どっとさくらの台本が流れるのは完了 `shiori2-protocol` の後（着地済み）。実機の確かめはその上で行う。
  - 同じウェーブ（C29）の約束: 面の解き手を今の作り方（別名の表 1 つを渡す形）のまま呼ぶテストの支えは、本 spec の変更の後も同じ形で呼べること。`alias.txt` の読み手はシェルを読む所の上限の近いファイルに足さず、兄弟の新しいファイルに置くこと。網羅台帳と §8 は本 spec の行だけを直すこと。これらは設計の段の Boundary Commitments へ渡す制約で、利用者に見える振る舞いは変えない。

## Requirements

### Requirement 1: シェルのフォルダの `alias.txt` を読む

**Objective:** As a 古い作りのシェルを使う利用者, I want シェルのフォルダの `alias.txt` に書いた別名が効くこと, so that 台本が別名で指した面が SSP と同じに出る

#### Acceptance Criteria

1. When シェルを読み込み、そのシェルのフォルダ直下に `alias.txt` がある, the areka shall その中の別名のブレス（`sakura.surface.alias`・`kero.surface.alias`）を `surfaces.txt` の別名のブレスと同じ書き方として読み、そのシェルの別名に加える。
2. Where シェルのフォルダに `alias.txt` が無い, the areka shall `surfaces.txt` の別名だけで面の指定を解き、`alias.txt` が無いことを異常として記録しない。
3. The areka shall `alias.txt` の文字を、`surfaces.txt` と同じ文字コードの決まりで読む（`alias.txt` は surfaces.txt の別名のブレスを書くための旧仕様のファイルのため）。
4. The areka shall `alias.txt` の中の別名のブレスでない記述から面の定義・面の絵の対応を作らない。
5. If シェルのフォルダの `alias.txt` が開けない, the areka shall ファイルのパスと理由を warn の水準で記録し、シェルの読み込みを失敗にせず `surfaces.txt` の別名だけで続ける。読めないバイトは `surfaces.txt` と同じく置き換えて読み、記録しない（1.3 と同じ決まり）。
6. When 同じキャラクターの同じ別名の名前を `alias.txt` と `surfaces.txt` の両方が定義する, the areka shall `surfaces.txt` の定義を毎回勝たせ、片方にしか無い名前はどちらの名前も効かせる（名前ごとに混ぜる）。正典が `alias.txt` を「旧仕様」「現在はsurfaces.txtに機能が統合されている」とするため。SSP の検体が無いので areka の決めとして §8 に記す。
7. The areka shall ゴーストのフォルダの `ghost/master/alias.txt` を、面の別名の読みのために開かない。
8. When 利用者がシェルを切り替える, the areka shall 切り替え先のシェルのフォルダの `alias.txt` と `surfaces.txt` の別名で、その後の面の指定を解く。

### Requirement 2: キャラクターごとの別名の表

**Objective:** As a 古い作りのシェルを使う利用者, I want 本体の別名は本体の面の指定に、相方の別名は相方の面の指定にだけ効くこと, so that 同じ名前や番号を本体と相方で別の面へ付け替えたシェルが正しく出る

#### Acceptance Criteria

1. The areka shall `sakura.surface.alias` を本体（キャラクターの番号 0）の別名として、`kero.surface.alias` を相方（キャラクターの番号 1）の別名として読む。
2. When 台本が本体の面を別名の名前で指す, the areka shall 本体の別名だけを引き、相方の別名を引かない。
3. When 台本が相方の面を別名の名前で指す, the areka shall 相方の別名だけを引き、本体の別名を引かない。
4. When 本体と相方の別名に同じ名前があり、別の番号を指す, the areka shall 本体の指定は本体の番号へ、相方の指定は相方の番号へ解く。
5. Where シェルが `char<N>.surface.alias`（N は 2 以上）の綴りで 3 人目からのキャラクターの別名を書く, the areka shall それをキャラクターの番号 N の別名として読む（正典の「char*.surface.alias（char*はSSPのみ）」）。
6. When 台本が、そのキャラクターの別名が 1 つも無いキャラクターの面を名前で指す, the areka shall 他のキャラクターの別名を借りない（`name,定義名` は Requirement 4 のとおり引く）。
7. When 同じキャラクターの別名の中で同じ名前が 2 度以上定義される, the areka shall 後に読んだ定義を毎回勝たせる（今の決めを保つ）。
8. The areka shall 接頭の無い `surface.alias` のブレスを、今と同じく別名として読まない（正典は綴りとして `sakura.`・`kero.`・`char*.` の 3 つだけを書く）。

### Requirement 3: 数字の別名と番号の順

**Objective:** As a どっとさくらのような古いシェルを使う利用者, I want 数字の名前の別名が SSP と同じ順で効くこと, so that 持っていない面の番号を持っている面へ付け替えたシェルで、台本の `\s[9]` が面 7 になる

#### Acceptance Criteria

1. When 台本の面の指定が数字で、そのキャラクターの別名にその数字と同じ名前がある, the areka shall 別名を先に引き、別名の番号を出す。その番号の面がシェルにあるかどうかに関わらない（SSP/2.9.38 で、面 0 を持つシェルの本体の別名 `0,[152]` に対し `\0\s[0]` が面 152 を出した）。
2. When 台本の面の指定が数字で、そのキャラクターの別名にその数字と同じ名前が無い, the areka shall 今と同じくその番号の面を指す。
3. The areka shall 面の指定 `-1` を、別名の有無に関わらず今と同じく非表示として扱う（SSP で `\s[-1]` が非表示になることを確かめた。鍵が `-1` の別名は検体に無いので、別名を見ないのは areka の決めとして §8 に記す）。
4. When どっとさくらのシェル `master` で台本が本体に `\s[9]` を指す, the areka shall 本体に面 7 を出す。
5. When どっとさくらのシェル `master` で台本が相方に `\s[13]` を指す, the areka shall 相方に面 11 を出す。
6. When どっとさくらのシェル `master` で台本が相方に `\s[9]` を指す, the areka shall 本体の別名 `9→7` を使わず、相方の番号 9 の指定として今と同じに扱う（SSP は「surface not found (9)」を記録した）。
7. When 既定の検体 emo2 で台本が相方に `\s[0]`・`\s[10]` を指す, the areka shall 相方の別名どおり面 2100・面 2110 を出す（今の面 0・面 10 から変わる。SSP と同じ振る舞い）。
8. When 台本の面の指定が頭に 0 を付けた数字（`\s[09]` など）で、そのキャラクターの別名にその字面と同じ名前が無い, the areka shall 数字の値の名前（`9`）の別名に当てず、番号の指定として解く（SSP/2.9.38 で、どっとさくらの `\0\s[09]` は別名 `9→7` に当たらなかった）。

### Requirement 4: surface ブレスの `name,定義名`

**Objective:** As a シェルの作者, I want surface ブレスに書いた `name,定義名` を台本の `\s[…]` で番号の代わりに使えること, so that 正典（2.8.24）どおりに名前で面を指せる

#### Acceptance Criteria

1. When surface ブレスに `name,定義名` があり、台本がその定義名で面を指す, the areka shall そのブレスの面の番号を出す。
2. The areka shall `name,定義名` を、どのキャラクターの面の指定からも引ける名前として扱う（面の定義はキャラクターで分かれないため）。
3. When 同じ文字列が、そのキャラクターの別名の名前と `name,定義名` の両方にある, the areka shall キャラクターの別名を毎回勝たせる（キャラクターごとの方が狭い指定のため。areka の決めとして §8 に記す）。
4. When 同じ定義名が 2 つ以上の面の `name` に書かれる, the areka shall 後に読んだ面を毎回出す（別名の後勝ちと同じ。areka の決めとして §8 に記す）。
5. When `name,定義名` の定義名が数字である, the areka shall 数字の別名と同じ順（Requirement 3）で解く（areka の決めとして §8 に記す）。
6. When 1 つの surface ブレスの見出しが複数の面の番号を指し、`name,定義名` を持つ, the areka shall 見出しの並びで最初の番号へ毎回解く（areka の決めとして §8 に記す）。

### Requirement 5: 面の指定の解き方を全部の道でそろえる

**Objective:** As a 利用者と開発者, I want 台本の面の指定が、再生でも文字の層の判定でも台本の検査でも同じ面に解かれること, so that 検査で通った台本が再生で別の面を出すことが無い

#### Acceptance Criteria

1. The areka shall 台本の再生で面を切り替える道、文字の層が `\s` の指定を判定する道、MCP の `check_script` が台本を判定する道で、同じキャラクター・同じシェル・同じ指定に対し同じ答え（面の番号・非表示・解けない）を返す。
2. When 別名を複数の番号で書いた名前を台本が指す, the areka shall 今と同じく並びの先頭の番号を毎回返す（正典は毎回どれかを選ぶと定めるが、本 spec では変えず、台帳の注記に残す）。
3. When 別名や `name` が解けた番号の面がシェルに無い, the areka shall 今の「無い面の番号」の扱い（記録と表示の扱い）を変えない。
4. When 台本の面の指定が、そのキャラクターの別名にも `name` にも無い名前である, the areka shall 今の「解けない指定」と同じく記録して、その指定を飛ばす。
5. The areka shall 同じ入力（シェルの設定のファイルと台本）に対し、毎回同じ解き方の答えを返す（読む順や表の並びで答えが揺れない）。
6. When シェルを読み直して、読み直しの前に出ていた面（またはその面が無いときの既定の面）を出し直す, the areka shall その面の番号を別名を通さずに出す（出し直しは台本の `\s` ではないので、別名の鍵と同じ番号でも付け替えない）。
7. The areka shall 起動の面と、読み直しで既定へ戻すときの面（descript の既定の面）を、今と同じく別名を通さず番号のまま出す（SSP は起動の台本がすぐ面を指すので測れなかった。areka の決めとして §8 に記す）。

### Requirement 6: 正典の網羅の記録

**Objective:** As a 開発者, I want 網羅台帳と互換の方針の文書が本 spec の着地後の状態を正しく示すこと, so that 正典の別名の何が満たされ、何が残るかを台帳だけで読める

#### Acceptance Criteria

1. When 本 spec が着地する, the 網羅台帳 shall 別名の行（`*,[*]`）の注記から「本体側の綴りが無い」「`alias.txt` を読む道が無い」の 2 つを外し、「番号を複数書いても先頭だけ」は残す。
2. When 本 spec が着地する, the 網羅台帳 shall `name,定義名` の行を、満たした状態と担当の spec へ改める。
3. When 本 spec が着地する, the 互換の方針の文書（`doc/COMPAT_ARCHITECTURE.md` §8） shall SSP で測って決めた点（数字の別名と番号の順・キャラクターごとの表・`alias.txt` を読むこと）と、正典が沈黙し検体で測れない点の areka の決め（`alias.txt` と `surfaces.txt` の勝ち負け・`name,定義名` の細目・鍵が `-1` の別名・`alias.txt` が開けないときは warn で続け、読めないバイトは記録しないこと）を、本 spec の行として記す。
4. When 本 spec が着地する, the 網羅台帳 shall シェルのページの行（`UKADOC Project シェル`）の注記から「`alias.txt` を読む経路が無い」を外す（ページ全体を指す粒度の行なので状態は変えない）。
5. The 網羅台帳と §8 の直し shall 本 spec の行だけに留め、同じウェーブの他の spec の行を書き換えない。

### Requirement 7: 決定論のテストと実機の確かめ

**Objective:** As a 開発者, I want 別名の読みと解き方が決定論のテストで固定され、検体で実機の確かめがあること, so that 後の変更で別名が黙って落ちても気付ける

#### Acceptance Criteria

1. The areka shall 次の場合を決定論のテストで固定する: `alias.txt` だけに別名がある・`alias.txt` と `surfaces.txt` の両方にある（同じ名前と違う名前）・本体と相方で同じ名前が違う番号を指す・数字の名前の別名（その番号の面がある場合と無い場合）・`name,定義名`・`alias.txt` が無い・`alias.txt` が開けない・emo2 の相方の `\s[0]`・`\s[10]`。
2. The areka shall 各テストで、別名を読まなかったら落ちることを確かめる形にする（別名の無いシェルでも通るだけのテストにしない）。
3. When どっとさくらを実機で起動し、本体に `\s[9]` を指す台本を流す, the areka shall 本体に面 7 を出し、その証跡（areka の MCP の面の写しかログ）を残す。
4. The 実機の確かめ shall 実機の根・検体・一時フォルダをワークツリーの `target\` の下だけに置く。
