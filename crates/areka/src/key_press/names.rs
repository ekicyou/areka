//! キー名の表（仮想キーから OnKeyPress の Reference0・Reference1 の値を引く）。

/// 左右を区別する仮想キー（160〜165）を 16・17・18 に写す。ほかはそのまま。
pub(super) fn normalize_vk(vk: u16) -> u16 {
    match vk {
        160 | 161 => 16,
        162 | 163 => 17,
        164 | 165 => 18,
        _ => vk,
    }
}

/// キー名一覧の名前。無ければ 10 進の数。左右を区別する名前は返さない。
///
/// 一覧: <https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_keyname>
pub(super) fn reference0(vk: u16) -> String {
    let vk = normalize_vk(vk);
    let name = match vk {
        // 英字・数字の仮想キーは、大文字・数字の文字コードと同じ値。
        65..=90 => return char::from(b'a' + (vk - 65) as u8).to_string(),
        48..=57 => return (vk - 48).to_string(),
        96..=105 => return (vk - 96).to_string(),
        112..=135 => return format!("f{}", vk - 111),
        8 => "back",
        9 => "tab",
        12 => "clear",
        13 => "return",
        16 => "shift",
        17 => "control",
        18 => "alt",
        19 => "pause",
        20 => "capslock",
        21 => "kana",
        25 => "kanji",
        27 => "escape",
        32 => "space",
        33 => "pageup",
        34 => "pagedown",
        35 => "end",
        36 => "home",
        37 => "left",
        38 => "up",
        39 => "right",
        40 => "down",
        44 => "printscreen",
        45 => "insert",
        46 => "delete",
        47 => "help",
        106 => "*",
        107 => "+",
        109 | 189 => "-",
        110 | 190 => ".",
        111 | 191 => "/",
        144 => "numlock",
        145 => "scrolllock",
        146 => "=",
        186 => ":",
        187 => ";",
        188 => ",",
        192 => "@",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "^",
        _ => return vk.to_string(),
    };
    name.to_string()
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
