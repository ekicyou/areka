//! 断る綴り・リンクとジャンクション・見出しの読み取り・1 枚と合計の上限のテスト。検体は `target\` の下に作る。

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;

/// 幅と高さだけを書いた PNG の見出し。
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

/// JPEG の区切り 1 つ。長さは中身から付ける。
fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len() + 2).unwrap().to_be_bytes();
    [&[0xff, marker], &len[..], data].concat()
}

fn frame(marker: u8, width: u16, height: u16) -> Vec<u8> {
    let ([h1, h2], [w1, w2]) = (height.to_be_bytes(), width.to_be_bytes());
    segment(marker, &[8, h1, h2, w1, w2, 1, 1, 0x11, 0])
}

fn jpeg(segments: &[Vec<u8>]) -> Vec<u8> {
    [&[0xff, 0xd8], &segments.concat()[..]].concat()
}

/// 説明書のフォルダ `readme` と、その外を持つ一時フォルダ。
fn readme_folder(label: &str) -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target(label);
    let folder = tmp.child("readme");
    fs::create_dir_all(&folder).unwrap();
    (tmp, folder)
}

fn put(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// `head` で始まり、`len` まで 0 で埋めたファイル。
fn put_sized(path: &Path, head: &[u8], len: u64) {
    let mut file = File::create(path).unwrap();
    file.write_all(head).unwrap();
    file.set_len(len).unwrap();
}

/// ほかの誰も中身を読めないように開いておく。
fn lock(path: &Path) -> File {
    let file = OpenOptions::new().read(true).share_mode(0).open(path);
    let file = file.unwrap();
    assert!(File::open(path).is_err(), "読めないようにできていない");
    file
}

/// `link` に `target` を指すジャンクションを作る（`cmd /c mklink /J`・管理者は要らない）。
fn junction(link: &Path, target: &Path) {
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("cmd を起こせる");
    assert!(
        out.status.success() && link.exists(),
        "ジャンクションを作れない"
    );
}

fn load(folder: &Path, written: &str) -> Result<LoadedImage, Refused> {
    TabImages::new(folder).load(written)
}

fn size(loaded: Result<LoadedImage, Refused>) -> Result<(u32, u32), Refused> {
    loaded.map(|image| (image.width, image.height))
}

const MISSING: Refused = Refused::Unreadable(ErrorKind::NotFound);

#[test]
fn a_relative_path_inside_the_folder_is_loaded_with_its_bytes() {
    let (_tmp, folder) = readme_folder("md-images-inside");
    put(&folder.join("a.png"), &png(3, 2));
    put(&folder.join(r"img\deep\b.jpg"), &jpeg(&[frame(0xc0, 5, 4)]));
    let image = load(&folder, "a.png").unwrap();
    assert_eq!(&image.bytes[..], png(3, 2));
    assert_eq!((image.width, image.height), (3, 2));
    for written in [
        "img/deep/b.jpg",
        r"img\deep\b.jpg",
        "./img//deep/./b.jpg",
        "IMG/Deep/B.JPG",
        "img%5Cdeep%2fb.jpg",
    ] {
        assert_eq!(size(load(&folder, written)), Ok((5, 4)), "{written}");
    }
}

#[test]
fn percent_encoding_is_undone_once_before_looking() {
    let (_tmp, folder) = readme_folder("md-images-percent");
    for name in ["my pic.png", "絵.png", "100%.png", "%zz.png", "a%20b.png"] {
        put(&folder.join(name), &png(1, 1));
    }
    for written in [
        "my%20pic.png",
        "my pic.png",
        "%E7%B5%B5.png",
        "絵.png",
        "100%.png",
        "%zz.png",
        "a%2520b.png",
    ] {
        assert_eq!(size(load(&folder, written)), Ok((1, 1)), "{written}");
    }
    assert_eq!(load(&folder, "%8AG.png"), Err(Refused::Encoding));
}

/// フォルダが無ければ、ファイルに触った時点で「見つからない」になる。綴りの理由が返るのは、触る前に断ったとき。
#[test]
fn forbidden_spellings_are_refused_before_touching_any_file() {
    let tmp = TempPath::under_target("md-images-spelling");
    let absent = tmp.child("absent");
    assert_eq!(load(&absent, "a.png"), Err(MISSING));
    for written in [
        "",
        ".",
        "./",
        "/a.png",
        r"\a.png",
        "%2Fa.png",
        "%5ca.png",
        "//server/share/a.png",
        r"\\server\share\a.png",
        "%5C%5Cserver%5Cshare%5Ca.png",
        r"\\?\C:\a.png",
        r"\\.\COM1",
        r"\??\C:\a.png",
        r"C:\a.png",
        "C:/a.png",
        "C:a.png",
        "C%3Aa.png",
        "..",
        "../a.png",
        r"..\a.png",
        "img/../a.png",
        "img/../../a.png",
        "%2e%2e/a.png",
        "%2E%2E%5Ca.png",
        ".%2e/a.png",
        ".../a.png",
        ".. /a.png",
        "http://example.invalid/a.png",
        "https://example.invalid/a.png",
        "HTTPS:a.png",
        "file:///C:/a.png",
        "file:a.png",
        "data:image/png;base64,AAAA",
        "ftp://example.invalid/a.png",
        "a.png:x",
        "a.png::$DATA",
        "a.png%3Ax",
        "NUL",
        "nul.png",
        "CON",
        "img/con.a.png",
        "AUX/a.png",
        "PRN",
        "COM1.png",
        "COM\u{b9}.png",
        "lpt9",
        "NUL .png",
        "com1%20%20.png",
        "a.png.",
        "a.png ",
        "a.png%20",
        "img./a.png",
        "img /a.png",
        "a.png%00",
        "a%00.png",
        "a%0A.png",
        "a*.png",
        "a?.png",
        "a.png?x=1",
        "a<b.png",
        "a|b.png",
        "a\"b.png",
    ] {
        assert_eq!(load(&absent, written), Err(Refused::Spelling), "{written}");
    }
}

#[test]
fn names_that_only_look_forbidden_are_looked_for() {
    let (_tmp, folder) = readme_folder("md-images-lookalike");
    for name in [
        ".a.png",
        "a .png",
        " a.png",
        "a..b.png",
        "console.png",
        "a#b.png",
    ] {
        put(&folder.join(name), &png(1, 1));
        assert_eq!(size(load(&folder, name)), Ok((1, 1)), "{name}");
    }
}

#[test]
fn junctions_are_refused_wherever_they_point() {
    let (tmp, folder) = readme_folder("md-images-junction");
    let outside = tmp.child("outside");
    put(&outside.join("a.png"), &png(1, 1));
    put(&folder.join(r"real\sub\a.png"), &png(1, 1));
    junction(&folder.join("out"), &outside);
    junction(&folder.join("inside"), &folder.join("real"));
    junction(&folder.join(r"real\up"), &folder);
    for written in [
        "out/a.png",
        "inside/sub/a.png",
        "real/up/real/sub/a.png",
        "out",
        "out/missing.png",
    ] {
        assert_eq!(load(&folder, written), Err(Refused::Link), "{written}");
    }
    assert_eq!(size(load(&folder, "real/sub/a.png")), Ok((1, 1)));
}

#[test]
fn links_at_or_above_the_folder_itself_are_not_checked() {
    let (tmp, folder) = readme_folder("md-images-linked-folder");
    put(&folder.join("a.png"), &png(1, 1));
    let linked = tmp.child("linked");
    junction(&linked, &folder);
    assert_eq!(size(load(&linked, "a.png")), Ok((1, 1)));
}

#[test]
fn missing_files_and_folders_are_refused() {
    let (_tmp, folder) = readme_folder("md-images-missing");
    fs::create_dir(folder.join("dir.png")).unwrap();
    assert_eq!(load(&folder, "a.png"), Err(MISSING));
    assert_eq!(load(&folder, "sub/a.png"), Err(MISSING));
    assert_eq!(load(&folder, "dir.png"), Err(Refused::NotFile));
}

#[test]
fn the_contents_decide_the_kind_not_the_name() {
    let (_tmp, folder) = readme_folder("md-images-contents");
    put(&folder.join("a.jpg"), &png(3, 2));
    put(&folder.join("b.png"), &jpeg(&[frame(0xc2, 5, 4)]));
    put(&folder.join("c.txt"), &png(7, 6));
    put(&folder.join("text.png"), b"not a picture");
    put(&folder.join("gif.png"), b"GIF89a\x01\0\x01\0\0\0\0;");
    put(&folder.join("empty.png"), b"");
    assert_eq!(size(load(&folder, "a.jpg")), Ok((3, 2)));
    assert_eq!(size(load(&folder, "b.png")), Ok((5, 4)));
    assert_eq!(size(load(&folder, "c.txt")), Ok((7, 6)));
    for name in ["text.png", "gif.png", "empty.png"] {
        assert_eq!(load(&folder, name), Err(Refused::NotImage), "{name}");
    }
}

#[test]
fn png_size_comes_from_the_first_header() {
    let real = crate::png_image::encode_png(&[0; 3 * 2 * 4], 3, 2);
    assert_eq!(pixel_size(&real), Some((3, 2)));
    let whole = png(3, 2);
    assert_eq!(pixel_size(&whole[..24]), Some((3, 2)));
    for len in 0..24 {
        assert_eq!(pixel_size(&whole[..len]), None, "{len}");
    }
    let mut other_chunk = whole.clone();
    other_chunk[12..16].copy_from_slice(b"IDAT");
    assert_eq!(pixel_size(&other_chunk), None);
    let mut wrong_length = whole;
    wrong_length[11] = 12;
    assert_eq!(pixel_size(&wrong_length), None);
}

#[test]
fn jpeg_size_comes_from_the_first_frame() {
    let app = segment(0xe0, b"JFIF\0");
    // A thumbnail inside a segment must not be taken for the picture itself.
    let exif = segment(0xe1, &jpeg(&[frame(0xc0, 160, 120)]));
    let huffman = segment(0xc4, &[0; 17]);
    let found = [
        jpeg(&[app.clone(), exif, huffman, frame(0xc0, 640, 480)]),
        jpeg(&[vec![0xff, 0xff], frame(0xc1, 640, 480)]),
        jpeg(&[vec![0xff, 0x01, 0xff, 0xd0], frame(0xc2, 640, 480)]),
        jpeg(&[frame(0xc0, 640, 480), frame(0xc0, 1, 1)]),
    ];
    for bytes in found {
        assert_eq!(pixel_size(&bytes), Some((640, 480)), "{bytes:x?}");
    }
}

/// 向きの印 1 つだけの EXIF の区切り。
fn oriented(big: bool, orientation: u16) -> Vec<u8> {
    let short = |n: u16| {
        if big {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let long = |n: u32| {
        if big {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let mut data = b"Exif\0\0".to_vec();
    data.extend(if big { b"MM" } else { b"II" });
    data.extend(short(42));
    data.extend(long(8));
    data.extend(short(1));
    data.extend([short(0x0112), short(3)].concat());
    data.extend(long(1));
    data.extend([short(orientation), short(0)].concat());
    data.extend(long(0));
    segment(0xe1, &data)
}

#[test]
fn a_photo_shown_on_its_side_has_its_width_and_height_swapped() {
    let photo = frame(0xc0, 640, 480);
    for big in [false, true] {
        for orientation in 0..=9 {
            let bytes = jpeg(&[oriented(big, orientation), photo.clone()]);
            let shown = if (5..=8).contains(&orientation) {
                (480, 640)
            } else {
                (640, 480)
            };
            assert_eq!(pixel_size(&bytes), Some(shown), "{big} {orientation}");
        }
    }
}

#[test]
fn a_broken_orientation_mark_is_ignored() {
    let whole = oriented(false, 6);
    // Cut before the end of the entry's value.
    for len in 4..whole.len() - 6 {
        let bytes = jpeg(&[segment(0xe1, &whole[4..len]), frame(0xc0, 640, 480)]);
        assert_eq!(pixel_size(&bytes), Some((640, 480)), "{len}");
    }
    let mut far = whole;
    far[14..18].fill(0xff);
    let bytes = jpeg(&[far, frame(0xc0, 640, 480)]);
    assert_eq!(pixel_size(&bytes), Some((640, 480)));
}

#[test]
fn broken_jpeg_segments_have_no_size() {
    let good = frame(0xc0, 640, 480);
    let mut long = good.clone();
    long[3] += 1;
    let broken = [
        jpeg(&[]),
        jpeg(&[vec![0xff, 0xe0, 0, 0], good.clone()]),
        jpeg(&[vec![0xff, 0xe0, 0, 1], good.clone()]),
        jpeg(&[vec![0xff, 0xe0, 0xff, 0xff], good.clone()]),
        jpeg(&[long]),
        jpeg(&[segment(0xc0, &[8, 1, 0xe0, 2])]),
        jpeg(&[vec![0], good.clone()]),
        jpeg(&[vec![0xff, 0], good.clone()]),
        jpeg(&[vec![0xff, 0xd9], good.clone()]),
        jpeg(&[segment(0xda, &[0; 4]), good.clone()]),
        jpeg(&[vec![0xff; 9]]),
        good.clone(),
    ];
    for bytes in broken {
        assert_eq!(pixel_size(&bytes), None, "{bytes:x?}");
    }
    let whole = jpeg(&[segment(0xe0, b"JFIF\0"), good]);
    for len in 0..whole.len() {
        assert_eq!(pixel_size(&whole[..len]), None, "{len}");
    }
}

#[test]
fn jpeg_headers_are_read_in_one_pass() {
    let len = MAX_IMAGE_BYTES as usize;
    let started = Instant::now();
    assert_eq!(
        pixel_size(&[&[0xff, 0xd8][..], &vec![0xff; len]].concat()),
        None
    );
    assert_eq!(pixel_size(&jpeg(&vec![segment(0xe0, &[]); len / 4])), None);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_picture_with_no_width_or_height_is_refused() {
    let (_tmp, folder) = readme_folder("md-images-zero");
    put(&folder.join("w.png"), &png(0, 5));
    put(&folder.join("h.png"), &png(5, 0));
    put(&folder.join("h.jpg"), &jpeg(&[frame(0xc0, 5, 0)]));
    for name in ["w.png", "h.png", "h.jpg"] {
        assert_eq!(load(&folder, name), Err(Refused::NotImage), "{name}");
    }
}

#[test]
fn one_picture_is_held_to_the_pixel_limit() {
    let (_tmp, folder) = readme_folder("md-images-pixels");
    let limit = u32::try_from(MAX_IMAGE_PIXELS).unwrap();
    put(&folder.join("tall.png"), &png(1, limit));
    put(&folder.join("wide.png"), &png(limit, 1));
    put(&folder.join("over.png"), &png(1, limit + 1));
    // 65,536 × 65,536 is 0 in 32 bits.
    put(&folder.join("wrap.png"), &png(65_536, 65_536));
    put(&folder.join("max.png"), &png(u32::MAX, u32::MAX));
    assert_eq!(size(load(&folder, "tall.png")), Ok((1, limit)));
    assert_eq!(size(load(&folder, "wide.png")), Ok((limit, 1)));
    for name in ["over.png", "wrap.png", "max.png"] {
        assert_eq!(load(&folder, name), Err(Refused::TooManyPixels), "{name}");
    }
}

#[test]
fn a_file_over_the_size_limit_is_refused_without_reading() {
    let (_tmp, folder) = readme_folder("md-images-size");
    put_sized(&folder.join("max.png"), &png(1, 1), MAX_IMAGE_BYTES);
    let over = folder.join("over.png");
    put_sized(&over, &png(1, 1), MAX_IMAGE_BYTES + 1);
    let _locked = lock(&over);
    assert_eq!(size(load(&folder, "max.png")), Ok((1, 1)));
    assert_eq!(load(&folder, "over.png"), Err(Refused::TooLarge));
}

#[test]
fn the_same_file_is_read_once_whether_shown_or_refused() {
    let (_tmp, folder) = readme_folder("md-images-once");
    put(&folder.join(r"img\a.png"), &png(3, 2));
    put(&folder.join("bad.png"), b"x");
    let mut images = TabImages::new(&folder);
    let first = images.load("img/a.png").unwrap();
    assert_eq!(images.load("bad.png"), Err(Refused::NotImage));
    fs::remove_file(folder.join(r"img\a.png")).unwrap();
    put(&folder.join("bad.png"), &png(1, 1));
    for written in ["img/a.png", r".\IMG\A.png", "img%2Fa%2Epng"] {
        let again = images.load(written).unwrap();
        assert!(Arc::ptr_eq(&first.bytes, &again.bytes), "{written}");
    }
    assert_eq!(images.load("BAD.png"), Err(Refused::NotImage));
}

#[test]
fn a_16_mib_file_is_not_shown_from_the_fifth_time_on() {
    let (_tmp, folder) = readme_folder("md-images-five");
    put_sized(&folder.join("big.png"), &png(1, 1), MAX_IMAGE_BYTES);
    put(&folder.join("small.png"), &png(1, 1));
    let mut images = TabImages::new(&folder);
    for nth in 1..=4 {
        assert_eq!(size(images.load("big.png")), Ok((1, 1)), "{nth}");
    }
    assert_eq!(size(images.load("big.png")), Err(Refused::TabTotal));
    assert_eq!(images.load("small.png"), Err(Refused::TabTotal));
    assert_eq!(images.load("missing.png"), Err(Refused::TabTotal));
    assert_eq!(images.load("../a.png"), Err(Refused::Spelling));
}

#[test]
fn a_file_that_would_pass_the_byte_total_is_not_read() {
    let (_tmp, folder) = readme_folder("md-images-total-bytes");
    put_sized(&folder.join("big.png"), &png(1, 1), MAX_IMAGE_BYTES);
    put(&folder.join("small.png"), &png(1, 1));
    let mut images = TabImages::new(&folder);
    for _ in 0..4 {
        images.load("big.png").unwrap();
    }
    let _locked = lock(&folder.join("small.png"));
    assert_eq!(images.load("small.png"), Err(Refused::TabTotal));
}

#[test]
fn the_pixel_total_counts_every_showing() {
    let (_tmp, folder) = readme_folder("md-images-total-pixels");
    put(
        &folder.join("half.png"),
        &png(1, MAX_TAB_IMAGE_PIXELS as u32 / 2),
    );
    put(&folder.join("dot.png"), &png(1, 1));
    let mut images = TabImages::new(&folder);
    images.load("half.png").unwrap();
    images.load("half.png").unwrap();
    assert_eq!(images.load("dot.png"), Err(Refused::TabTotal));
    assert_eq!(images.load("half.png"), Err(Refused::TabTotal));
}

#[test]
fn files_read_and_refused_count_toward_the_byte_total() {
    let (_tmp, folder) = readme_folder("md-images-refused-bytes");
    put(&folder.join("small.png"), &png(1, 1));
    let mut images = TabImages::new(&folder);
    for name in ["1.png", "2.png", "3.png", "4.png"] {
        put_sized(&folder.join(name), b"x", MAX_IMAGE_BYTES);
        assert_eq!(images.load(name), Err(Refused::NotImage), "{name}");
    }
    assert_eq!(images.load("small.png"), Err(Refused::TabTotal));
    assert_eq!(images.load("missing.png"), Err(Refused::TabTotal));
}

#[test]
fn a_refused_file_counts_only_the_once_it_is_read() {
    let (_tmp, folder) = readme_folder("md-images-refused-once");
    put_sized(&folder.join("text.png"), b"x", MAX_IMAGE_BYTES);
    put_sized(&folder.join("big.png"), &png(1, 1), MAX_IMAGE_BYTES);
    let mut images = TabImages::new(&folder);
    for _ in 0..5 {
        assert_eq!(images.load("text.png"), Err(Refused::NotImage));
    }
    for nth in 1..=3 {
        assert_eq!(size(images.load("big.png")), Ok((1, 1)), "{nth}");
    }
    assert_eq!(size(images.load("big.png")), Err(Refused::TabTotal));
}

#[test]
fn a_picture_refused_for_its_pixels_counts_its_bytes_but_not_its_pixels() {
    let (_tmp, folder) = readme_folder("md-images-refused-pixels");
    let half = MAX_TAB_IMAGE_PIXELS as u32 / 2;
    put_sized(&folder.join("over.png"), &png(u32::MAX, 1), MAX_IMAGE_BYTES);
    put(&folder.join("half.png"), &png(1, half));
    put_sized(&folder.join("big.png"), &png(1, 1), MAX_IMAGE_BYTES);
    let mut images = TabImages::new(&folder);
    assert_eq!(images.load("over.png"), Err(Refused::TooManyPixels));
    for _ in 0..2 {
        assert_eq!(size(images.load("half.png")), Ok((1, half)));
    }

    let mut images = TabImages::new(&folder);
    assert_eq!(images.load("over.png"), Err(Refused::TooManyPixels));
    for _ in 0..3 {
        assert_eq!(size(images.load("big.png")), Ok((1, 1)));
    }
    assert_eq!(size(images.load("big.png")), Err(Refused::TabTotal));
}

/// ほかの口が中身に鍵を掛けたファイルは、開けても読み取りで失敗する。
#[test]
fn a_file_that_opens_but_fails_to_read_counts_toward_the_byte_total() {
    let (_tmp, folder) = readme_folder("md-images-refused-read");
    let locked = folder.join("locked.png");
    put_sized(&locked, &png(1, 1), MAX_IMAGE_BYTES);
    put_sized(&folder.join("big.png"), &png(1, 1), MAX_IMAGE_BYTES);
    let holder = File::open(&locked).unwrap();
    holder.lock().unwrap();
    assert!(File::open(&locked).is_ok(), "開くところで失敗している");
    let mut images = TabImages::new(&folder);
    let refused = size(images.load("locked.png"));
    assert!(
        matches!(refused, Err(Refused::Unreadable(_))),
        "{refused:?}"
    );
    for _ in 0..3 {
        assert_eq!(size(images.load("big.png")), Ok((1, 1)));
    }
    assert_eq!(size(images.load("big.png")), Err(Refused::TabTotal));
}

#[test]
fn each_refused_target_is_logged_once_with_its_reason() {
    let (_tmp, folder) = readme_folder("md-images-log");
    put(&folder.join("a.png"), &png(1, 1));
    let long = format!("data:{}", "あ".repeat(200));
    let ((), events) = capture(|| {
        let mut images = TabImages::new(&folder);
        for written in ["../x.png", "a.png", "b.png", "../x.png", "b.png", &long] {
            _ = images.load(written);
        }
    });
    let cut = format!("data:{}", "あ".repeat(95));
    let expected = [
        ("../x.png", "Spelling"),
        ("b.png", "Unreadable(NotFound)"),
        (&cut, "Spelling"),
    ];
    assert_eq!(events.len(), expected.len(), "{events:?}");
    let shown_folder = folder.display().to_string();
    for (event, (source, reason)) in events.iter().zip(expected) {
        assert_eq!(event.level, tracing::Level::WARN);
        assert_eq!(event.field_str("event"), Some("readme_image_refused"));
        assert_eq!(event.field_str("source"), Some(source));
        assert_eq!(event.field("reason"), Some(reason));
        assert_eq!(event.field("folder"), Some(&shown_folder[..]));
    }
}
