# winmd

WinUI の型を bindgen へ渡すためのメタデータ（`.winmd`）の置き場。`winui/` は上流のファイルをそのまま写したもので、手で直さない。

## 出どころ（`winui/`）

| 項目 | 値 |
| --- | --- |
| リポジトリ | https://github.com/microsoft/windows-rs |
| コミット | `ac9f713f12ba61f08ad93636c7b5d602988b8320` |
| フォルダ | `crates/tools/reactor-metadata/winmd`（27 ファイル、合計 2,511,016 バイト） |
| 木のハッシュ | `6e34c79412d7c464dae7e911e87fc1ce68b4bea1` |
| 元の Windows App SDK | 2.6.4 |
| ライセンス | `MIT OR Apache-2.0` |
| 対応する `windows-reactor` の版 | 0.101.0 |

写した後に `git ls-tree` で `winui` の木のハッシュが上と同じになること。`.gitattributes` の `*.winmd -text` で改行変換を止め、バイトをそのまま保つ。`winui/` には `.winmd` 以外を置かない。

## 版を上げるときの写し直し

1. 上流の新しいコミットを決め、`windows-reactor` の版と元の Windows App SDK の版を確かめる。
2. 新しい空フォルダ（`target\` の下）へそのコミットだけを浅く取得し、`crates/tools/reactor-metadata/winmd` の `.winmd` を取り出す（取り出した物は実行しない）。
3. `winui/` の中身を全部消してから取り出した 27 ファイル（増減があればその数）を写す。
4. `git add` の後、`git ls-tree` で `winui` の木のハッシュが上流のそのフォルダの木のハッシュと一致するのを確かめる。
5. このファイルのコミット・木のハッシュ・バイト数・版を書き換え、`cargo run -p tool-bindings` で束縛を作り直して差分を確かめる。
