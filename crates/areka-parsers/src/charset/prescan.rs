//! charset 宣言の先読み（ファイル全体の行・内部・非公開）。
//!
//! バイト列全体を実エンコード非依存に行で走査し `charset,<name>` 宣言を抽出する。
//! charset 名は ASCII 前提ゆえ、宣言の行は ASCII で読め、
//! ほかの行の実エンコードに依存しない。宣言の位置は問わない。
//! `areka-shiori-client` の `scan_charset_header` と揃うのは位置を問わない点だけで、
//! 宣言が重なったときは違う（ここは最初の宣言を採り、あちらは SSP で測った後勝ち）。
//! 公開面（`mod.rs`）は本モジュールを `pub` 公開しない（内部専用・消費側は `decode` と `readme`）。

/// ファイル全体の行の先読みで charset 宣言名を抽出する。
///
/// 手順:
/// 1. 先頭の UTF-8 BOM（`EF BB BF`）を走査開始前に読み飛ばす。
///    BOM を宣言の行の一部と読んで取り逃さないための一意方針。
/// 2. BOM 除去後のファイル全体を、位置を問わず走査対象とする。
///    行は UTF-8 で読めない字を代替文字にして読む（鍵が ASCII の `charset` なら宣言で、
///    読めない値は decode が解けないラベルとして記録する）。
/// 3. 走査対象を CRLF/LF 寛容に行分割し、各行を **最初のカンマのみ** で
///    `key` / `value` に分ける。`key` を trim・大小無視で `charset` と比較し、
///    一致すれば `value` を trim した文字列を返す。カンマ `,` が唯一の
///    区切りで、`charset:` 等の異体は一致しない。
///
/// 宣言がどの行にも見つからなければ「宣言なし」として `None` を返す。
///
/// 純粋関数（環境非依存・panic せず・`Result` を返さない）。消費側は `decode` と、1 行目だけを渡す `readme`。
pub(super) fn prescan_charset(bytes: &[u8]) -> Option<String> {
    let after_bom = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);

    // CR は行内容の trim で吸収されるため、LF 分割のみで CRLF に対応する。
    for line in after_bom.split(|&b| b == b'\n') {
        // Shift_JIS の本文などの読めない字は代替文字にする（宣言の行の値に混ざっても黙って飛ばさない）。
        let text = String::from_utf8_lossy(line);
        let Some((key, value)) = text.split_once(',') else {
            continue; // カンマ無し行（`charset:` 異体を含む）はスキップ。
        };
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#charset_2c_6587_5b57_30b3_30fc_30c9:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#charset_2c_6587_5b57_30b3_30fc_30c9:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#charset_2c_6587_5b57_30b3_30fc_30c9:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#charset_2c_6587_5b57_30b3_30fc_30c9:1
        if key.trim().eq_ignore_ascii_case("charset") {
            return Some(value.trim().to_string());
        }
    }

    None
}
