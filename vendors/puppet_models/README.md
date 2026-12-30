# テスト用のモデル

パペットのテストが読むモデルの、出どころ・ライセンス・クレジットを書きます。

git に置くモデルは `empty08.inx` だけです。ほかの 4 つは `models.tsv` の URL から取り寄せ、`target/puppet-models/` に置きます。`models.tsv` は見出し行のないタブ区切りで、列は左から名前・バイト数・SHA-256・URL です。

## empty08.inx

- 出どころ: <https://github.com/Inochi2D/inochi2d/blob/08aa172c65b2f908aa8393301ce6fa85415da4d7/examples/empty08.inx>
- 大きさ: 702 バイト
- SHA-256: `b56a0377034fed6bf658820b1a009252605c1c47ffbb58168d011dc129d330fd`
- ライセンス: BSD-2-Clause（全文は下の「Inochi2D のライセンス」）
- クレジット: Inochi2D Project・Kitsunebi Games

## ada-static.inx

- 出どころ: <https://github.com/Inochi2D/inochi2d/blob/08aa172c65b2f908aa8393301ce6fa85415da4d7/examples/ada-static.inx>
- ライセンス: リポジトリ全体は BSD-2-Clause（全文は下の「Inochi2D のライセンス」）。絵の利用条件を別に書いた文は見つかりません。
- クレジット: Inochi2D Project・Kitsunebi Games（モデルの中の作者の欄は空です）

`ada-static.inx` はテストだけに使います。`nicxlive-sys` と `nicxlive` の 2 クレートの包みにも、areka の配布物にも入れません。

## Arch Chan Model.inp

- 出どころ: <https://github.com/Speykious/arch-chan/blob/ed43dcf7e88d56f79d2e42fecb084bf6923f44e0/Inochi2D/Arch%20Chan%20Model.inp>
- ライセンス: [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/)（出どころの `LICENSE.md` と `README.md`）
- クレジット: CC0 なので表示の義務はありません。配布元は Speykious/arch-chan です。

## Aka.inx

- 出どころ: <https://github.com/Inochi2D/example-models/blob/cd95dd00ddff63b1f7d2b84a19914c3c70d05945/Aka.inx>
- ライセンス: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)（出どころの `README.md`）
- クレジット: Design & Rigging: seagetch
- 変更: していません。

## Midori.inx

- 出どころ: <https://github.com/Inochi2D/example-models/blob/cd95dd00ddff63b1f7d2b84a19914c3c70d05945/Midori.inx>
- ライセンス: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)（出どころの `README.md`）
- クレジット: Design & Rigging: seagetch
- 変更: していません。

## Inochi2D のライセンス

`empty08.inx` と `ada-static.inx` に当たります。

```text
BSD 2-Clause License

Copyright (c) 2020-2026, Inochi2D Project
Copyright (c) 2020-2026, Kitsunebi Games
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
