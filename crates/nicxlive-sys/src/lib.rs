//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の生の束縛。

// 名前を使わないと rustc は libz-sys をリンクせず、nicxlive が呼ぶ zlib の関数が見つからない。
use libz_sys as _;
