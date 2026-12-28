//! 鍵の表: 鍵ごとの住み場所・名前で書いてよいか・既定値を 1 つの表で決める。

use crate::key::parse_dotted;
use crate::pull::PullShape;
use crate::vocab::dotted::{
    DOTTED_ROOTS, GENERIC_PROP_NAMES, SET_EFFECTIVE, SET_EFFECTIVE_FULL_KEYS,
};

/// SET 分類の 3 分岐。
///
/// [`classify_set`] が key を検査して返す。各分岐は [`apply`](crate::actor::apply) の Set アームで
/// 対応する [`Effect`](crate::actor::Effect) へ写る。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetClass {
    /// SET 有効群の正準語彙（[`crate::vocab::dotted::SET_EFFECTIVE`] 登録）→ 書込なし・warn＋記録のみ。
    RuntimeCommand,
    /// 正準語彙外の自由 dotted key → asker 別 host 区画への反映。
    StoreWrite,
    /// SET 無効な正準語彙 → 書込なし・呼出は Ok（正典沈黙の areka 裁量・対応表記録）。
    NotSettable,
}

/// 値の住み場所。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// ロックなしで読む速い住み場所。
    Fast,
    /// メモリーの sqlite（揮発）。
    Memory,
    /// 層ごとのファイルの sqlite（覚える値）。
    File,
}

/// 外から来た名前で書いてよいか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByName {
    /// 書ける。
    Writable,
    /// 断る。
    Refused(Refusal),
}

/// 名前で書くのを断る理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// areka の中の決まった書き手だけが書く。
    FixedWriterOnly,
    /// 運行の命令として予約された名前（SET 有効群）。
    RuntimeCommand,
    /// 書けない正準の語彙。
    NotSettable,
    /// 点つきの名前として読めない。
    Unreadable,
}

/// 行の見つけ方（[`rule_of`] はこの並びの順に当てる）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMatch {
    /// SET 有効群（[`SET_EFFECTIVE`]）に半角の英字の大小を区別せず完全一致するか、名前の形がフルキーの形の表に当たる。
    SetEffective,
    /// 名前の形（選択子を `(*)` に寄せた正準の文字・[`PullShape`] と同じ作り方）。
    Shape(&'static str),
    /// 根が [`DOTTED_ROOTS`] のどれか。
    Root,
    /// 葉が [`GENERIC_PROP_NAMES`] のどれか。
    Leaf,
    /// 読める名前のうち、上のどれにも当たらない自由な鍵。
    Free,
    /// 点つきの名前として読めない（表の外の決まった行だけが持つ）。
    Unreadable,
}

/// 鍵の表の 1 行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyRow {
    /// 行の見つけ方。
    pub matches: KeyMatch,
    /// 住み場所（`None` はどこにも書かない）。
    pub home: Option<Home>,
    /// 名前で書いてよいか。
    pub by_name: ByName,
    /// 値が無いときの既定値。
    pub default: Option<&'static str>,
}

const fn file(shape: &'static str) -> KeyRow {
    KeyRow {
        matches: KeyMatch::Shape(shape),
        home: Some(Home::File),
        by_name: ByName::Refused(Refusal::FixedWriterOnly),
        default: None,
    }
}

const fn file_default(shape: &'static str, default: &'static str) -> KeyRow {
    KeyRow {
        default: Some(default),
        ..file(shape)
    }
}

const fn fast(shape: &'static str) -> KeyRow {
    KeyRow {
        matches: KeyMatch::Shape(shape),
        home: Some(Home::Fast),
        by_name: ByName::Refused(Refusal::FixedWriterOnly),
        default: None,
    }
}

const fn memory(matches: KeyMatch, by_name: ByName) -> KeyRow {
    KeyRow {
        matches,
        home: Some(Home::Memory),
        by_name,
        default: None,
    }
}

static FREE_ROW: KeyRow = memory(KeyMatch::Free, ByName::Writable);

static UNREADABLE_ROW: KeyRow = KeyRow {
    matches: KeyMatch::Unreadable,
    home: None,
    by_name: ByName::Refused(Refusal::Unreadable),
    default: None,
};

/// 本番の鍵の表。
pub static KEY_TABLE: &[KeyRow] = &[
    KeyRow {
        matches: KeyMatch::SetEffective,
        home: None,
        by_name: ByName::Refused(Refusal::RuntimeCommand),
        default: None,
    },
    file("areka.window.scope(*).x"),
    file("areka.window.scope(*).y"),
    file("areka.balloon.offset.scope(*).x"),
    file("areka.balloon.offset.scope(*).y"),
    file("areka.balloon.offset.scope(*).scaling"),
    file("areka.window.scope(*).adjacent"),
    file("areka.boot.count"),
    file("areka.vanish.count"),
    file("areka.last.ghost"),
    file("areka.last.balloon"),
    file("areka.last.shell"),
    file("areka.last.running"),
    file("areka.baseware.roots"),
    file("areka.ghost_swap.mode"),
    file("areka.alias.ghost"),
    file("areka.alias.balloon"),
    file("areka.alias.shell"),
    file_default("areka.scaling.shell", "100"),
    file_default("areka.scaling.balloonsync", "true"),
    file_default("areka.window.raiseontalk", "true"),
    file("areka.animated_image.max_frames"),
    file("areka.animated_image.max_pixels"),
    file("areka.animated_image.max_total_pixels"),
    file_default("areka.log.keepdays", "7"),
    file_default("areka.osnotification.receive", "false"),
    fast("currentghost.scope(*).scaling"),
    fast("currentghost.balloon.scope(*).scaling"),
    fast("currentghost.scope(*).currentmonitor.dpi"),
    fast("currentghost.balloon.scope(*).currentmonitor.dpi"),
    memory(KeyMatch::Root, ByName::Refused(Refusal::NotSettable)),
    memory(KeyMatch::Leaf, ByName::Refused(Refusal::NotSettable)),
    FREE_ROW,
];

/// 鍵の決まりを引く（読めない名前は表の外の断る行）。
///
/// 読めない名前は先に断る。以降は見つけ方の順（SET 有効群 → 名前の形 → 根 → 葉 → 自由な鍵）で当て、表の行の並びには依らない。
/// 表は [`validate`] を通っている前提。自由な鍵の行が無い表では既定の自由な鍵の行を返す。
pub fn rule_of(table: &'static [KeyRow], key: &str) -> &'static KeyRow {
    let Ok(path) = parse_dotted(key) else {
        return &UNREADABLE_ROW;
    };
    let find = |pred: &dyn Fn(&KeyMatch) -> bool| table.iter().find(|row| pred(&row.matches));

    let shape = PullShape::of(&path);
    let set_effective = SET_EFFECTIVE
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(key))
        || SET_EFFECTIVE_FULL_KEYS
            .iter()
            .any(|(_, form)| fits_full_key(shape.as_str(), form));
    if set_effective && let Some(row) = find(&|m| *m == KeyMatch::SetEffective) {
        return row;
    }
    if let Some(row) = find(&|m| matches!(m, KeyMatch::Shape(s) if *s == shape.as_str())) {
        return row;
    }
    let root = path
        .segs
        .first()
        .is_some_and(|s| DOTTED_ROOTS.contains(&s.name.as_str()));
    if root && let Some(row) = find(&|m| *m == KeyMatch::Root) {
        return row;
    }
    let leaf = path
        .segs
        .last()
        .is_some_and(|s| GENERIC_PROP_NAMES.contains(&s.name.as_str()));
    if leaf && let Some(row) = find(&|m| *m == KeyMatch::Leaf) {
        return row;
    }
    find(&|m| *m == KeyMatch::Free).unwrap_or(&FREE_ROW)
}

/// 名前の形がフルキーの形に当たるか（形の `char*` は `char` と 1 桁以上の数字に当たる）。
fn fits_full_key(shape: &str, form: &str) -> bool {
    let (mut shape, mut form) = (shape.split('.'), form.split('.'));
    loop {
        match (shape.next(), form.next()) {
            (None, None) => return true,
            (Some(s), Some(f)) if s == f || (f == "char*" && is_char_n(s)) => {}
            _ => return false,
        }
    }
}

fn is_char_n(seg: &str) -> bool {
    seg.strip_prefix("char")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// 同じ形の行が 2 つ在る・形が解けない・自由な鍵の行が無い、を見つける。
pub fn validate(table: &[KeyRow]) -> Result<(), String> {
    let mut seen: Vec<KeyMatch> = Vec::with_capacity(table.len());
    for row in table {
        let matches = match row.matches {
            KeyMatch::Shape(shape) => {
                let parsed = PullShape::parse(shape)
                    .map_err(|e| format!("名前の形が解けない: {shape:?} ({e:?})"))?;
                if parsed.as_str() != shape {
                    return Err(format!(
                        "名前の形が正準の文字でない: {shape:?}（正準は {:?}）",
                        parsed.as_str()
                    ));
                }
                row.matches
            }
            other => other,
        };
        if seen.contains(&matches) {
            return Err(format!("同じ形の行が 2 つ在る: {matches:?}"));
        }
        seen.push(matches);
    }
    if !seen.contains(&KeyMatch::Free) {
        return Err("自由な鍵の行が無い".to_string());
    }
    Ok(())
}

/// SET 対象の名前を 3 つの分かれ方へ仕分ける（[`KEY_TABLE`] から導く・I/O なし）。
pub fn classify_set(key: &str) -> SetClass {
    match rule_of(KEY_TABLE, key).by_name {
        ByName::Writable => SetClass::StoreWrite,
        ByName::Refused(Refusal::RuntimeCommand) => SetClass::RuntimeCommand,
        ByName::Refused(Refusal::NotSettable | Refusal::FixedWriterOnly | Refusal::Unreadable) => {
            SetClass::NotSettable
        }
    }
}

#[cfg(test)]
#[path = "keytable_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "keytable_full_key_tests.rs"]
mod full_key_tests;
