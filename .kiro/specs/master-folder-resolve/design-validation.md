# 設計の検証: master-folder-resolve

- 検証した日とコミット: 2026-12-23・`7da8af4`
- 対象: `design.md`。`requirements.md`・`research.md` と、設計が名指すコードを突き合わせた。
- コードを読んで検索しただけで、ビルドもテストも走らせていない（Linux 上の作業）。
- **判定: GO（条件つき）**。タスクを作る前に、下の指摘 1・2 を `design.md` に反映する。

## 要約

選んだ結果を型 `GhostHome` に入れ、起動の始めから席まで同じ値を渡す骨組みは、今のコードに合っている。`ConfigInputs` を組む本番の箇所は確かに 3 つで、倒れ先の再試行も `\![reload,shiori]` もそこを通り直さない。直す点は 2 つある。置き場の直下だけ「内側の見分け」を外す例外が要件 2.4 を破ることと、引数の型を替える影響の洗い出しに漏れがあることである。

## 重大な指摘

### 🔴 指摘 1: 置き場の直下で見分けを外す例外が、入れ物の中の `ghost\` をゴーストとして目録に載せる

- **問題**: 設計は、親が登録済みの置き場なら `locate_in_store` を使い、名前が `ghost` でも新しい置き場を認める。ところが、置き場 `<根>\ghost\` そのものが入れ物の形になっていることがある。書庫の中身を `<根>\ghost\` へ直に展開すると、`<根>\ghost\ghost\master\descript.txt`（`type,ghost`）と `<根>\ghost\shell\master\` ができる。フォルダ名が `ghost` のゴーストを展開し、その親を根に登録したときも同じ形になる。
- **影響**: `scan_ghosts`（`crates/areka-ghost/src/catalog.rs:168`）は、今はこの `ghost\` を載せない。設計どおりに作ると載る。ほかにゴーストが無ければ、今は置くフォルダの形を告知するのに対し、`ghost\` を選んで進み、`<根>\ghost\ghost\shell\master` が無いので `ShellDirMissing`（`crates/areka-parsers/src/package/resolve_shell.rs:197`）になる（同じ名前の最上位のシェルが無い場合）。メニュー・`--random` の候補にも入る。`--ghost` で渡したときも、親が置き場なので断られない。要件 2.4 と、`master` を持たない入れ物の目録を変えない要件 6.1 に反する。
- **直し方（推奨）**: 例外をやめ、名前が `ghost`・`shell` のフォルダでは、どの入口でも新しい置き場を見ない。`locate_in_store`、根の並びを受ける `catalog_roots::ghost_home`、`shell` のときに親を調べる分岐、入口ごとの表が要らなくなり、2 体目の入口の「空の並びで見る」も消える。代わりに、この 2 つの名前を持つ新しい置き場のゴーストは使えなくなる。名前を避けることは、もう作者向けの文書に書く予定である。要件 2.1〜2.3 には「フォルダ名が `ghost`・`shell` のものを除く」を足し、開発者の承認を得る。例外を残すなら、置き場が入れ物の形か（隣に `shell\` があるかなど）を確かめる条件が要る。
- **要件**: 2.1〜2.4・6.1
- **設計の場所**: 「内側のフォルダの見分け」の表、D5、`catalog_master_tests.rs` の「`<根>\ghost\ghost\` は載る」、Open Questions の 2

### 🔴 指摘 2: 引数の型を替える範囲に漏れがあり、要件 9.5 の確かめが 1 つの crate に届かない

- **問題**: 「変えるファイル」に無いが、直さないとコンパイルが通らないか、扱いを決めないといけない箇所がある。
  1. `crates/areka-seriko/tests/common/mod.rs:223` と `crates/areka-seriko/src/bind_tests.rs:370` が `resolve_with_shell` に `&Path` を渡す。`areka-seriko` は「触った 7 crate」に入っていない。
  2. `crates/areka/src/main.rs:677` が `c.cfg.ghost_root` を読む（SHIORI の失敗の告知に載せるフォルダ）。
  3. シェル名なしの入口 4 つの扱いが書かれていない: `crates/areka-placement/src/lib.rs:521` `prepare_ghost_windows`、同 `:570` `prepare_ghost_windows_with_work_area`（テスト用）、`crates/areka-placement/src/source.rs:122` `load_descript_source`、`crates/areka-runtime/src/assets.rs:217` `build_boot_assets`。`&Path` のまま中で選ぶなら、「薄い入口を残さない」と食い違い、見張りの許可表にも行が要る。
  4. 3 の入口を `&GhostHome` に替えるなら、`crates/areka-placement/examples/window-placement.rs:221` と `crates/areka-runtime/examples/collision-probe/setup.rs:35` も直す。設計は「開発の道具はそのまま動く」と書き、`crates/pilot/examples/` しか挙げていない。
- **影響**: `areka-seriko` のコンパイルの失敗は、触った crate のテストでは見つからず、`/kiro-complete` の全体テストで初めて出る。3 を決めないと、実装する人がタスクごとに違う形を選ぶ。
- **直し方**: 1・2・4 をファイルの計画に足し、確かめる crate に `areka-seriko` を加えて 8 つにする。3 はどれも本番の呼び手が無いので、同じく `&GhostHome` を受ける形にそろえる。
- **要件**: 9.5・9.6
- **設計の場所**: 「変えるファイル」、「Out of Boundary」、「今までの動きの確かめ」、「見張り」の表

## 良い点

> 今の形: `ConfigInputs`・`BalloonRoute` は `areka-interface/src/seat_current.rs`、`BootContext` は `boot_context.rs`。

1. **選ぶ時刻が 1 つに決まる**: `ConfigInputs` を組む 3 か所（`boot_config.rs:377`・`ghost_switch_boot.rs:412`・`ghost_seat_extra.rs:86`）で選ぶので、起動の前の記憶、書けるかの確かめ、窓の配置、実行系、席が同じ master を使う（要件 3.8・4.3）。記録を 1 件にする条件（要件 5.3）も同じ場所で満たせる。
2. **誤りを見つけられる**: 引数の型を替えるので、選んでいないパスを渡すとコンパイルが止まる。起動の後に値の違う `master\descript.txt` を書き足すテストは、席での選び直しを必ず見つける。

## 流れをたどった結果

> 今の形: `layer_root` は `areka-runtime/src/shell_memory.rs` で、`frame/switch.rs` の `set_shell_dir` が呼ぶ。`hooks.rs` は無い。

| 流れ | 結果 |
|---|---|
| 起動（引数・`--ghost`・記憶・無作為） | `resolve_boot_with` の 1 か所を通る。起動の前のインストールは、解決より先に済む（`install/startup.rs`）ので、選んだ値は古くならない |
| 倒れ先の再試行 | `ghost_session.rs:490` で写した値を使う。選び直さない |
| シェルの切り替え・スコープの追加 | `SwitchBuildRequest::Shell`・`ScopeSources`・`hooks.rs` の `layer_root`。計画に全部ある |
| `\![reload,descript]` | `reload.rs:718`〜`:730`。計画にある |
| `\![reload,ghost]`・切り替え・更新の後 | `boot_into` を通り、間のインストールの後に選ぶ。切り替え先が既定のゴーストなら既定へ戻さず致命にする（`ghost_switch_between.rs:93`）ので、同じゴーストの記録は 2 件にならない |
| 2 体目・前回の並びの復元 | `boot_extra_seat_with` の 1 か所を通る |
| 更新・`accept`・説明書・アイコン | 席の値で足りる。`updateother` はシェルとバルーンだけなので、動いていないゴーストの master は要らない |
| `--offline-dump` | 3 か所（`read_ghost`・`load_shell`・合成の色空間）が 1 つの値で済む |
| エイリアス・一時の置き場 | `ghost_at` と `scan_ghosts` を通る。指摘 1 のほかに問題は無い |

本番のコードで master を組む箇所（13 か所）と 2 つ上へ上がる箇所（2 か所）を検索し直し、設計に無いものは見つからなかった。今までの置き場だけのゴーストでは、エラーの種類とパスは変わらない。

## 軽い指摘

1. **`ghost_label` の倒れ先**: 今は、末尾の名前が取れないとき（`.` や `..` で終わる相対パス）に master のパスを出す（`shiori_wiring.rs:353`）。設計は「末尾の名前を返す」としか書いていない。同じ倒れ先を残すと書く。
2. **末尾の区切り**: 起動の引数が `C:\emo2\` のとき、今の `config.rs:55` は上がるときに末尾の区切りを落とす。渡されたつづりをそのまま持つと、`GhostPlace.root` に区切りが残る。ファイルの引き当ては変わらない見込みだが、`GhostHome` が区切りを落とすか、残してよい理由を書く。
3. **見張りの対象**: `is_production_source`（`sync_send_guard_test.rs:89`）は `_test_support.rs` を除くが、`test_support.rs` と `session_tests/mod.rs` は除かない。`areka-ghost/src/test_support.rs:113`、`areka-placement/src/test_support.rs:219`、`areka/src/session_tests/mod.rs:43` が当たる。許可表に載せるか、除く条件を足す。
4. **`boot_home` の呼び手**: 「3 か所だけ」と決めているが、見張りの語に `boot_home(` が無い。1 語足せば、記録が 2 件になる変更を見つけられる。
5. **`BootShell.home` と `GhostBootOptions.ghost_root`**: 入れ物のパスが 2 か所に入り、食い違っても分からない。`boot_wired` で、`home` があるときは両方が同じことを `debug_assert` で確かめる。
6. **`running_name` の呼び手**: `reload.rs:409` は `CurrentGhost` から `ghost` だけを写して渡している。引数を `&CurrentGhost` にするとここも直す。`reload.rs` は計画にあるが、この箇所は書かれていない。
7. **Open Questions の 2**: 断られる入口に、起動の引数・2 体目・エイリアスが抜けている。指摘 1 を推奨どおりに直せば、項目ごと書き直しになる。
8. **steering**: `.kiro/steering/structure.md:360` は、起点を `ghost/master/descript.txt` だけと書いている。完了のときに直す。

## 作り込みすぎの有無

指摘 1 の例外（`locate_in_store`・`ghost_home`・入口ごとの表）は、`ghost`・`shell` という名前のゴーストだけのための仕組みで、削れる。`MasterChoice`・`SkipReason`・見張りは、要件 5.2・9.6 が求めているので残す。およそ 230 行のテストの書き換えは多いが、理由が書かれていて受け入れられる。

## 最終の判定

**GO（条件つき）**。骨組み・依存の向き・要件との対応に問題は無く、2 つの指摘はどちらも部品の分け方を変えずに `design.md` の中で直せる。

次にすること:
1. 設計の討議で指摘 1 の直し方を決める。推奨案なら、要件 2.1〜2.3 に除く条件を足す。
2. 指摘 2 の箇所を「変えるファイル」と確かめる crate に足す。軽い指摘の 1〜6 も同じときに反映する。
3. `/kiro-spec-tasks master-folder-resolve` でタスクを作る。
