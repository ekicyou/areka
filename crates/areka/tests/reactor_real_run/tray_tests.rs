//! アイコンの増減の走りの、画面に触れない読みと組み立ての決定論テスト。

use super::*;

const TASKBAR: [i32; 4] = [0, 1040, 1920, 1080];
const OVERFLOW: [i32; 4] = [1500, 800, 1800, 1030];

#[test]
fn an_icon_inside_the_open_overflow_or_on_the_taskbar_is_visible_there() {
    assert_eq!(
        placement(Some([1600, 900, 1632, 932]), Some(OVERFLOW), Some(TASKBAR)),
        Some("overflow")
    );
    assert_eq!(
        placement(Some([1700, 1044, 1732, 1076]), None, Some(TASKBAR)),
        Some("taskbar")
    );
    assert_eq!(
        placement(Some([10, 10, 42, 42]), Some(OVERFLOW), Some(TASKBAR)),
        None
    );
    assert_eq!(placement(None, Some(OVERFLOW), Some(TASKBAR)), None);
}

#[test]
fn the_overflow_is_opened_from_the_chevron_until_the_icon_sits_inside_it() {
    assert_eq!(
        reveal_step(Some("taskbar"), false, false),
        Reveal::LeftClick
    );
    assert_eq!(reveal_step(Some("overflow"), true, true), Reveal::Ready);
    assert_eq!(reveal_step(Some("taskbar"), true, false), Reveal::LeftClick);
    assert_eq!(reveal_step(None, true, false), Reveal::Escape);
    assert_eq!(reveal_step(None, false, false), Reveal::WinB);
    assert_eq!(reveal_step(Some("taskbar"), false, true), Reveal::Ready);
}

#[test]
fn foreground_moving_to_the_reactor_windows_is_a_miss_and_to_a_character_is_unmeasured() {
    assert_eq!(foreground_answer(true, None), "met");
    assert_eq!(foreground_answer(true, Some(true)), "met");
    assert_eq!(foreground_answer(false, Some(true)), "not_met");
    assert_eq!(
        foreground_answer(false, Some(false)),
        "unmeasured(character_window)"
    );
    assert_eq!(foreground_answer(false, None), "not_met");
}

#[test]
fn icon_lines_are_read_for_uid_ghost_and_picture() {
    let line = "INFO areka_reactor::reactor_thread::tray: event=\"tray_icon_updated\" seat=2 \
                ghost=\"えも？？\" uid=12 picture=\"standard\" size=32 why=\"changed\" attempts=1";
    assert_eq!(uid_of(line), Some(12));
    assert_eq!(quoted(line, "ghost"), Some("えも？？"));
    assert_eq!(quoted(line, "picture"), Some("standard"));
    assert_eq!(quoted(line, "seat"), None);
    assert!(line.contains(" uid=12 ") && !line.contains(" uid=1 "));
}

#[test]
fn the_descript_gets_the_new_name_and_exactly_one_icon_line() {
    let text = "charset,UTF-8\r\nname,えも？？\r\nicon,old.ico\r\nsakura.name,むらさき\r\n";
    let out = with_icon(text, "emo2ani", "tray.ani");
    assert_eq!(descript_name(&out), Some("emo2ani"));
    assert_eq!(
        out,
        "charset,UTF-8\r\nname,emo2ani\r\nsakura.name,むらさき\r\nicon,tray.ani\r\n"
    );
    assert_eq!(descript_name(text), Some("えも？？"));
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

#[test]
fn the_icon_file_holds_one_32_bit_image_with_its_mask() {
    let ico = ico_bytes(32, [1, 2, 3, 4]);
    assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
    let (size, offset) = (u32_at(&ico, 14) as usize, u32_at(&ico, 18) as usize);
    assert_eq!(offset, 22);
    assert_eq!(size, 40 + 32 * 32 * 4 + 32 * 4);
    assert_eq!(ico.len(), offset + size);
    assert_eq!(u32_at(&ico, 22), 40);
    assert_eq!(u32_at(&ico, 30), 64, "高さは色と AND マスクの 2 枚分");
    assert_eq!(&ico[62..66], &[1, 2, 3, 4]);
}

#[test]
fn the_ani_holds_one_icon_per_frame_in_order() {
    let ani = ani_bytes(32, &ANI_FRAMES);
    assert_eq!(&ani[..4], b"RIFF");
    assert_eq!(u32_at(&ani, 4) as usize, ani.len() - 8);
    assert_eq!(&ani[8..12], b"ACON");
    assert_eq!(&ani[12..16], b"anih");
    assert_eq!(u32_at(&ani, 20), 36);
    assert_eq!(u32_at(&ani, 24), 2, "コマの数");
    assert_eq!(u32_at(&ani, 52), 1, "コマはアイコン");
    assert_eq!(&ani[56..60], b"LIST");
    assert_eq!(&ani[64..68], b"fram");
    let ico = ico_bytes(32, ANI_FRAMES[0]);
    assert_eq!(&ani[68..72], b"icon");
    assert_eq!(u32_at(&ani, 72) as usize, ico.len());
    assert_eq!(&ani[76..76 + ico.len()], ico.as_slice(), "1 コマ目は赤");
    let second = 76 + ico.len();
    assert_eq!(&ani[second..second + 4], b"icon");
    assert_eq!(
        &ani[second + 8..second + 8 + ico.len()],
        ico_bytes(32, ANI_FRAMES[1]).as_slice()
    );
    assert_eq!(second + 8 + ico.len(), ani.len());
}
