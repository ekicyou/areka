//! host-32 x64 側 SHIORI/3.0 ワイヤコーデック（純粋・決定的・Win32 非依存）。
//!
//! x64 親プロセス専用。helper（i686）はバイト proxy に徹し、このモジュールを参照しない
//! （SHIORI/3.0 の組立と `Value:` parse は x64 親側に閉じる）。
//!
//! - [`build_request`] — イベント（ID＋References）から request バイト列を組み立てる汎用ビルダ。
//! - [`parse_response`] / [`ParsedResponse`] — response バイト列の寛容なワイヤパーサ。
//!
//! ## 設計原則
//! - **汎用ビルダ**: `id` と `references` は verbatim に写す。OnBoot 等の特定イベント固有の分岐や
//!   既定 Reference を埋め込まない。
//! - **文字コードで分岐しない**: 組み立てた全文を `req.charset` の 1 本の経路で符号化し、
//!   `Charset` ヘッダにはその正規名を書く（綴りと実バイト列が常に一致）。
//!   UTF-8 を特別扱いする近道は置かない。
//! - **単一差替点**: `Sender` は `ShioriRequest.headers.sender` の値をそのまま書く。ハードコードした
//!   `"SSP"` 等の詐称はしない（呼び手が `"areka"` を渡す）。

/// SHIORI/3.0 request の request line 種別（kanade の gateway と helper の道が渡す Get / Notify の wire 表現）。
///
/// - [`Method::Get`] — 応答を要するイベント（`GET SHIORI/3.0`）。
/// - [`Method::Notify`] — 片道通知イベント（`NOTIFY SHIORI/3.0`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// 応答を要するイベント（request line `GET SHIORI/3.0`）。
    Get,
    /// 片道通知イベント（request line `NOTIFY SHIORI/3.0`）。
    Notify,
}

use crate::charset::Charset;
use crate::request_headers::RequestHeaders;

/// codec への入力（イベント個別知識を持たない汎用ビルダ入力）。
///
/// `id` はイベント名（`ID` ヘッダ値）、`references` は `Reference0..N`（0 起点連番で
/// 連番付与）、`headers` は追加のヘッダ（`SecurityLevel`・`SecurityOrigin`・`Sender`・`SenderType`）。
pub struct ShioriRequest<'a> {
    /// request line 種別（`GET` / `NOTIFY`）。
    pub method: Method,
    /// `ID` ヘッダ値（イベント名）。汎用ゆえ特定イベントの分岐を持たない。
    pub id: &'a str,
    /// `Reference0..N` に 0 起点連番で写す References。空なら Reference 行なし。
    pub references: &'a [String],
    /// 追加のヘッダ（解釈しない wire 値・`Sender` を含む単一差替点）。
    pub headers: RequestHeaders<'a>,
    /// `Status` ヘッダの wire 値。`None` ⇒ ヘッダ行を出さない／`Some(v)` ⇒ `Status: v` を1行。
    /// **値は解釈しない**（汎用 codec・語彙は kanade が所有）。
    pub status: Option<&'a str>,
    /// 全文の符号化に使う文字コード。`Charset` ヘッダにはこの正規名を書く。
    pub charset: Charset,
}

/// 欠番の印。Reference の並びの中でこの値と一致する位置は、行を出さずに番号だけ進める。
///
/// NUL 1 文字は見出しの値として線に載せられない文字で、実際の Reference の値と重ならない。
/// `OnTranslate` の Reference3 の区切り（バイト値 1）とも重ならない。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnTranslate:1
pub const ABSENT_REFERENCE: &str = "\u{0}";

/// 符号化済みの要求（2 つの事実）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedRequest {
    /// `req.charset` で符号化した request 全文のバイト列（そのまま helper／IPC へ渡す）。
    pub bytes: Vec<u8>,
    /// 表せない文字を数値文字参照へ置換した文字数（0 なら置換なし）。
    /// 警告ログは呼び手（`CharsetNegotiator::note_request`）が担う。
    pub replaced: usize,
}

/// SHIORI/3.0 request バイト列を組み立てる（CRLF 区切り・空行終端）。
///
/// # 組立内容
/// - request line: `GET SHIORI/3.0` / `NOTIFY SHIORI/3.0`
/// - `Charset: <正規名>`（要求行の直後＝ASCII 範囲外を含み得る行より前）
/// - `SecurityLevel`・`SecurityOrigin`・`Sender`・`SenderType`（`req.headers` をこの順にそのまま・
///   解釈しない・`Sender` は単一差替点）
/// - `Status: <status>`（`req.status` が `Some` のときのみ・`SenderType` の後・`ID` の前）
/// - `ID: <id>`（汎用・特定イベント分岐なし）
/// - `Reference0`・`Reference1`・…（`references` を 0 起点連番で）。値が
///   [`ABSENT_REFERENCE`] の位置は行を出さず番号だけ進める（欠番）
///
/// 各行は CR+LF（0x0D 0x0A）で区切り、ヘッダ部の終端を空行（末尾二重 CRLF）で示す。
/// `X-MCP-PassThru-*` などの運ぶ見出しは、`req.headers.extra` に在るときだけ `ID` の直後に書く。
///
/// 組み立ては一旦 `String` で行い、**全文をまとめて** `req.charset` で符号化する
/// （ISO-2022-JP でも `Encoding::encode` が終端で ASCII 状態へ戻すため 1 回で足りる）。
/// UTF-8 のときの出力は入力文字列のバイト列と同一。
#[must_use]
pub fn build_request(req: &ShioriRequest) -> EncodedRequest {
    let request_line = match req.method {
        Method::Get => "GET SHIORI/3.0",
        Method::Notify => "NOTIFY SHIORI/3.0",
    };

    let mut out = String::new();
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#_30e1_30bd_30c3_30c9:1
    out.push_str(request_line);
    out.push_str("\r\n");
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Charset:1
    out.push_str("Charset: ");
    out.push_str(req.charset.name());
    out.push_str("\r\n");
    push_header_lines(&mut out, req);
    // 空行終端（末尾 "\r\n\r\n"）。
    out.push_str("\r\n");

    // 全文を 1 本の経路で符号化する。UTF-8 では `Cow::Borrowed` が返るので `into_owned` の複製 1 回で済む。
    let (bytes, replaced) = req.charset.encode(&out);
    EncodedRequest {
        bytes: bytes.into_owned(),
        replaced,
    }
}

/// `SecurityLevel` から `Reference` までのヘッダ行を `out` へ足す（開始行・`Charset`・終わりの空行は持たない）。
pub(crate) fn push_header_lines(out: &mut String, req: &ShioriRequest<'_>) {
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#SecurityLevel:1
    out.push_str("SecurityLevel: ");
    out.push_str(req.headers.security_level);
    out.push_str("\r\n");
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#SecurityOrigin_20_5bSSP_62e1_5f35_5d:1
    out.push_str("SecurityOrigin: ");
    out.push_str(req.headers.security_origin);
    out.push_str("\r\n");
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Sender:1
    out.push_str("Sender: ");
    out.push_str(req.headers.sender);
    out.push_str("\r\n");
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#SenderType_20_5bSSP_202.5.05_7e_62e1_5f35_5d:1
    out.push_str("SenderType: ");
    out.push_str(req.headers.sender_type);
    out.push_str("\r\n");
    // `Status` は `SenderType` の後・`ID` の前。`None` は行ごと省略。値は解釈せず verbatim（語彙は kanade が所有）。
    if let Some(status) = req.status {
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Status_20_5bSSP_62e1_5f35_5d:1
        out.push_str("Status: ");
        out.push_str(status);
        out.push_str("\r\n");
    }
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#ID:1
    out.push_str("ID: ");
    out.push_str(req.id);
    out.push_str("\r\n");
    for (name, value) in req.headers.extra {
        out.push_str(name);
        out.push_str(": ");
        out.push_str(value);
        out.push_str("\r\n");
    }
    push_references(out, req.references);
}

/// `Reference0..N` の行を `out` へ足す（0 起点連番）。2.x の組み立ても使う。
///
/// 欠番の印（[`ABSENT_REFERENCE`]）の位置は行を出さず、番号だけ進める（詰めない）。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Reference_2a:1
pub(crate) fn push_references(out: &mut String, references: &[String]) {
    for (n, reference) in references.iter().enumerate() {
        if reference == ABSENT_REFERENCE {
            continue;
        }
        out.push_str("Reference");
        out.push_str(&n.to_string());
        out.push_str(": ");
        out.push_str(reference);
        out.push_str("\r\n");
    }
}

// ---- response 解析 ----------------------------------------------------------

use crate::charset::CharsetPolicy;
use crate::error::ShioriError;
use crate::pass_thru::{PASS_THRU_PREFIXES, has_prefix};

/// 解析済み SHIORI/3.0 response（status を潰さず保持）。
///
/// `parse_response` は純粋なワイヤパーサであり、status を verbatim に保持する
/// （200/204/311/312/400/500/その他）。400/500 を `ShioriError::Status` へ写像したり
/// ドロップしたりはしない — その意味論的判断（400/500/`ErrorLevel` → エラー）は
/// 呼び手（`Shiori3Client::get`）が `status` を検分して行う。codec を純粋に保ち、
/// timeout と SHIORI エラーの区別は client に委ねる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedResponse {
    /// ステータスコード（200/204/311/312/400/500/その他・verbatim 保持）。
    pub status: u16,
    /// `Value` ヘッダ値（200 時にあり得る・欠落し得る＝`None`）。
    pub value: Option<String>,
    /// `ErrorLevel` ヘッダ（SSP 拡張・存在時のみ `Some`）。
    pub error_level: Option<String>,
    /// `ErrorDescription` ヘッダ（SSP 拡張・存在時のみ `Some`）。
    pub error_description: Option<String>,
    /// 応答の `Charset` ヘッダの生の値（頭の半角の空白とタブだけを落とした値・後ろは残す・省略時 `None`）。
    ///
    /// **採用するかの判断はここでは行わない**——解決も正規化もせず生の綴りを返すだけで、
    /// 採用と後退の規則は `CharsetNegotiator::note_response`（`charset.rs`）が所有する。
    pub charset_header: Option<String>,
    /// 復号で代替文字（U+FFFD）への置換があったか。
    ///
    /// 置換があっても解析は続行する。警告ログは呼び手（`note_response`）が担う。
    pub decode_had_errors: bool,
    /// 応答の `SecurityLevel` ヘッダの生の値（前後空白を落とした値・無ければ `None`）。
    ///
    /// 解釈しない（`local`／`external` の判定と読めない値の warn は kanade）。
    pub security_level: Option<String>,
    /// 頭が [`PASS_THRU_PREFIXES`] のどれかに一致した見出しの、名前と値（応答に現れた順・綴りのまま）。
    ///
    /// 値は頭の半角の空白とタブだけを落とす。同じ名前も全部残す。
    pub pass_thru: Vec<(String, String)>,
}

/// ヘッダの名前と値で削るのは半角の空白とタブだけ（全角の空白は残す）。
/// SSP で測った値（値の見出しと `Charset` の値）は頭だけ削り、測っていない名前と
/// `ErrorLevel`・`ErrorDescription`・`SecurityLevel` の値は前後を削る。
const HEADER_BLANKS: [char; 2] = [' ', '\t'];

/// 復号より先に、応答の `Charset` ヘッダの生の値をバイト列から走査する。
///
/// 行を LF で切り、行末の CR を落とし、`:` の手前をヘッダ名として ASCII 一致で比べる。
/// **位置は問わない**（正典は「望ましい」位置を示すのみ）。最後に一致した行の値
/// （SSP に合わせた後勝ち）を、頭の半角の空白とタブを落として返し、
/// `Charset` 行が無ければ `None`。後ろの空白は `Charset::for_label`（WHATWG の
/// ラベルの読み）が落とすので、残しても文字コードは解決できる。
///
/// 復号前ゆえバイト列のまま走るが、ASCII 走査で足りる: 対応集合（`Charset`）には UTF-16 系が
/// 入らないためヘッダ名の並ぶ領域は常に ASCII 互換である（ISO-2022-JP も ASCII 状態から
/// 始まる）。非 ASCII を含む値は
/// `from_utf8_lossy` で文字列化され、`Charset::for_label` が解決できないラベルとして退ける。
fn scan_charset_header(bytes: &[u8]) -> Option<String> {
    let mut found = None;
    for line in bytes.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let Some(colon) = line.iter().position(|&b| b == b':') else {
            continue;
        };
        let name = String::from_utf8_lossy(&line[..colon]);
        if name
            .trim_matches(HEADER_BLANKS)
            .eq_ignore_ascii_case("charset")
        {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Charset:2
            found = Some(
                String::from_utf8_lossy(&line[colon + 1..])
                    .trim_start_matches(HEADER_BLANKS)
                    .to_owned(),
            );
        }
    }
    found
}

/// response バイト列を解析する（CRLF/LF 受理・寛容）。
///
/// # 返り値
/// - well-formed（status 行から数値コードが取れる）→ `Ok(ParsedResponse{..})`。
///   400/500/311/312 を **含めて** status を verbatim に保持する。
/// - malformed → `Err(ShioriError::Parse)`。**理由は status 行の欠落・数値コードなしだけ**で、
///   不正なバイト並びでは失敗しない（代替文字で吸収して続行）。
///
/// 本関数は `ShioriError::Status` を **返さない**。非成功 status の意味論的写像は呼び手（client）の責務。
///
/// # 復号
/// ⑴ 復号より先に [`scan_charset_header`] で `Charset` ヘッダの生の値を拾う（位置不問）。
/// ⑵ 復号に使う文字コードを `policy` から決める——[`CharsetPolicy::Negotiate`] はヘッダが
///    `Charset::for_label` で解決できればそれ・できなければ方針の中の値、
///    [`CharsetPolicy::Force`] は常に方針の中の値（ヘッダを復号に用いない）。
/// ⑶ 全体を 1 本の経路で復号する（文字コードで分岐しない）。BOM は吸収せず 1 文字として
///    残る（`Charset::decode` は `decode_without_bom_handling` 相当。宣言と食い違う BOM で
///    交渉結果を黙って覆さないため）。
/// ⑷ 以降は下記の行解析を無変更で通す。
///
/// 採用（以後の要求にどの文字コードを使うか）はここでは決めない。生の値と置換の有無を
/// 事実として返し、`CharsetNegotiator::note_response` が判断する。
///
/// # 解析規則
/// - 行区切りは CR+LF を第一に、bare LF にも頑健（donor `parse_value` と同じ二段 split）。
/// - status 行（先頭行）: `SHIORI/3.0 <code> <reason>`。`<code>` を `u16` として抽出。
///   数値コードが取れなければ malformed（fail fast）。
/// - ヘッダ行: `名前: 値`。名前は前後の半角の空白とタブを削る。値の見出しの値は頭の半角の
///   空白とタブだけを削り（後ろと全角の空白は残す）、ほかの値は前後を削る。ヘッダ名の一致は
///   大文字小文字を無視。同じ名前のヘッダは後勝ち。
/// - `Value` → `value`。`ErrorLevel`/`ErrorDescription` → 各 `Option`。
///   `SecurityLevel` → `security_level`（生の値）。
/// - 頭が [`PASS_THRU_PREFIXES`] に一致するヘッダ → `pass_thru`（後勝ちにせず全部・値は頭だけを削る）。
/// - 未知ヘッダ（`Reference0`/`Marker`/任意）は無視し parse を失敗させない。
/// - `Charset` ヘッダ省略時は方針の中の文字コード（＝要求に用いた文字コード）を継承。
///
/// NUL 終端に依存せず、与えられたバイト長で解析する（len 厳守）。
pub fn parse_response(bytes: &[u8], policy: CharsetPolicy) -> Result<ParsedResponse, ShioriError> {
    parse_response_with(bytes, policy, "Value")
}

/// [`parse_response`] の本体。値の見出しの名前だけを `value_header` で受け取る
/// （3.0 は `Value`・2.x は `Sentence` など）。
/// 状態の番号・`Charset` の拾い方・読めない応答の判定は 3.0 と同じ。
pub(crate) fn parse_response_with(
    bytes: &[u8],
    policy: CharsetPolicy,
    value_header: &str,
) -> Result<ParsedResponse, ShioriError> {
    let charset_header = scan_charset_header(bytes);

    let charset = match policy {
        CharsetPolicy::Negotiate(inherited) => charset_header
            .as_deref()
            .and_then(|label| Charset::for_label(label).ok())
            .unwrap_or(inherited),
        CharsetPolicy::Force(forced) => forced,
    };

    let (text, decode_had_errors) = charset.decode(bytes);

    let mut lines = text.split("\r\n").flat_map(|l| l.split('\n'));

    let status_line = lines.next().ok_or(ShioriError::Parse)?;
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#_30b9_30c6_30fc_30bf_30b9_30b3_30fc_30c9:1
    let status = parse_status_code(status_line).ok_or(ShioriError::Parse)?;

    let HeaderFields {
        value,
        error_level,
        error_description,
        security_level,
        pass_thru,
    } = read_header_fields(lines, value_header);

    Ok(ParsedResponse {
        status,
        value,
        error_level,
        error_description,
        charset_header,
        decode_had_errors,
        security_level,
        pass_thru,
    })
}

/// 応答のヘッダ行から読む欄（状態の行は含まない）。
#[derive(Debug, Default)]
pub(crate) struct HeaderFields {
    pub(crate) value: Option<String>,
    pub(crate) error_level: Option<String>,
    pub(crate) error_description: Option<String>,
    pub(crate) security_level: Option<String>,
    pub(crate) pass_thru: Vec<(String, String)>,
}

/// 状態の行より後ろのヘッダ行から値・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` と、運ぶ見出しを読む。
pub(crate) fn read_header_fields<'a>(
    lines: impl Iterator<Item = &'a str>,
    value_header: &str,
) -> HeaderFields {
    let mut fields = HeaderFields::default();
    for line in lines {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim_matches(HEADER_BLANKS);
        if name.eq_ignore_ascii_case(value_header) {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#Value:1
            fields.value = Some(val.trim_start_matches(HEADER_BLANKS).to_string());
        } else if name.eq_ignore_ascii_case("ErrorLevel") {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#ErrorLevel_20_5bSSP_62e1_5f35_5d:1
            fields.error_level = Some(val.trim_matches(HEADER_BLANKS).to_string());
        } else if name.eq_ignore_ascii_case("ErrorDescription") {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#ErrorDescription_20_5bSSP_62e1_5f35_5d:1
            fields.error_description = Some(val.trim_matches(HEADER_BLANKS).to_string());
        } else if name.eq_ignore_ascii_case("SecurityLevel") {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#SecurityLevel_20_5bSSP_62e1_5f35_5d:1
            fields.security_level = Some(val.trim_matches(HEADER_BLANKS).to_string());
        } else if PASS_THRU_PREFIXES.iter().any(|p| has_prefix(name, p)) {
            fields.pass_thru.push((
                name.to_string(),
                val.trim_start_matches(HEADER_BLANKS).to_string(),
            ));
        }
        // 未知ヘッダは読み飛ばす。`Charset` は復号前に `scan_charset_header` が拾い済みなので腕を持たない。
    }
    fields
}

/// status 行 `SHIORI/3.0 <code> <reason>` から数値ステータスコードを抽出する。
///
/// バージョントークン（`SHIORI/3.0`）の直後の空白区切りトークンを `u16` として解釈する。
/// 数値コードが見つからなければ `None`（malformed）。前後の空白には頑健。
fn parse_status_code(status_line: &str) -> Option<u16> {
    // `SHIORI/3.0` 自体は `/` `.` を含み u16 化に失敗するので、最初にパースできたトークンを拾えばよい。
    status_line
        .split_whitespace()
        .find_map(|tok| tok.parse::<u16>().ok())
}

#[cfg(test)]
#[path = "shiori3_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shiori3_charset_tests.rs"]
mod charset_tests;
