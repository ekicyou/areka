//! 画面の画素を読み、2 つの印の位置と縞の崩れを調べる。

use std::path::PathBuf;

use crate::bindings::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, RECT, ReleaseDC, SRCCOPY,
    SelectObject,
};
use crate::geometry::{CHILD, STRIPES, View, shift, show, square};
use crate::log;

/// 画面で見つけた印（画面の座標）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marks {
    pub stripes: Option<RECT>,
    pub child: Option<RECT>,
    /// 縞が 1 px おきのまま写っているか。
    pub crisp: bool,
}

impl Marks {
    pub fn text(&self) -> String {
        let at = |r: &Option<RECT>| r.as_ref().map_or("none".into(), show);
        format!(
            "stripes={} child={} crisp={}",
            at(&self.stripes),
            at(&self.child),
            self.crisp
        )
    }
}

pub fn expected(view: &View) -> Marks {
    let place = |mark| Some(shift(square(mark), view.at.0, view.at.1));
    Marks {
        stripes: place(STRIPES),
        child: place(CHILD),
        crisp: true,
    }
}

/// `px` は `area` を上の行から並べた 0x00RRGGBB。
pub fn find(px: &[u32], area: &RECT) -> Marks {
    let width = (area.right - area.left) as usize;
    let rgb = |p: u32| ((p >> 16) & 255, (p >> 8) & 255, p & 255);
    let magenta = |p| matches!(rgb(p), (200.., ..=60, 200..));
    let green = |p| matches!(rgb(p), (..=60, 200.., ..=60));
    let bounds = |hit: &dyn Fn(u32) -> bool| {
        let mut found: Option<RECT> = None;
        for (i, _) in px.iter().enumerate().filter(|(_, p)| hit(**p)) {
            let (x, y) = ((i % width) as i32, (i / width) as i32);
            let r = found.get_or_insert(RECT {
                left: x,
                top: y,
                right: x + 1,
                bottom: y + 1,
            });
            r.left = r.left.min(x);
            r.right = r.right.max(x + 1);
            r.bottom = y + 1;
        }
        found
    };
    let stripes = bounds(&magenta);
    let crisp = stripes.is_some_and(|r| {
        (r.right - r.left, r.bottom - r.top) == (STRIPES.2, STRIPES.2)
            && (r.top..r.bottom).all(|y| {
                (r.left..r.right).all(|x| {
                    magenta(px[y as usize * width + x as usize]) == ((x - r.left) % 2 == 0)
                })
            })
    });
    let on_screen = |r: RECT| shift(r, area.left, area.top);
    Marks {
        stripes: stripes.map(on_screen),
        child: bounds(&green).map(on_screen),
        crisp,
    }
}

/// 画面の `area` を写す。値の並びは [`find`] のとおり。
fn grab(area: &RECT) -> Result<Vec<u32>, String> {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let mut px = vec![0u32; w as usize * h as usize];
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: 作った GDI の物はこの中で 1 回ずつ返す。`px` は w×h の 32 bit で、`info` の形と合う。
    // null の取っ手を受けた関数は失敗を返すだけなので、結果は最後の行数で見る。
    let lines = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp as _);
        let copied = BitBlt(mem, 0, 0, w, h, screen, area.left, area.top, SRCCOPY).as_bool();
        SelectObject(mem, old);
        let lines = if copied {
            GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                px.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS as u32,
            )
        } else {
            0
        };
        let _ = DeleteObject(bmp as _);
        let _ = DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        lines
    };
    if lines == h {
        Ok(px)
    } else {
        Err(format!("read {lines} of {h} lines"))
    }
}

/// 窓の矩形を写して BMP に書き、印を 1 行出す。
pub fn shot(view: &View, name: &str) -> Result<(), String> {
    let area = view.window();
    let px = grab(&area)?;
    let marks = find(&px, &area);
    let folder =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pilot-window-overflow");
    let path = folder.join(format!("{name}.bmp"));
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, bmp(&px, &area)))
        .map_err(|e| format!("{}: {:?}", path.display(), e.kind()))?;
    log(&format!(
        "[shot] {name} area={} {} as_expected={}",
        show(&area),
        marks.text(),
        marks == expected(view)
    ));
    Ok(())
}

fn bmp(px: &[u32], area: &RECT) -> Vec<u8> {
    const HEADER: u32 = 54;
    let size = HEADER + px.len() as u32 * 4;
    let mut out = Vec::with_capacity(size as usize);
    out.extend(b"BM");
    for v in [size, 0, HEADER, 40] {
        out.extend(v.to_le_bytes());
    }
    out.extend((area.right - area.left).to_le_bytes());
    out.extend((area.top - area.bottom).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend([0; 24]);
    out.extend(px.iter().flat_map(|p| p.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 200×150 の画面に、縞を `scale` 倍で、子をそのまま置く。
    fn screen(at: (i32, i32), scale: i32) -> (Vec<u32>, RECT) {
        let area = RECT {
            left: -50,
            top: 1000,
            right: 150,
            bottom: 1150,
        };
        let mut px = vec![0u32; 200 * 150];
        let mut put = |x: i32, y: i32, c| px[(y * 200 + x) as usize] = c;
        for y in 0..STRIPES.2 * scale {
            for x in (0..STRIPES.2 * scale).filter(|x| x / scale % 2 == 0) {
                put(at.0 + x, at.1 + y, 0xFF00FF);
            }
        }
        put(180, 140, 0x00FF00);
        (px, area)
    }

    #[test]
    fn marks_are_reported_in_screen_coordinates() {
        let (px, area) = screen((3, 4), 1);
        assert_eq!(
            find(&px, &area),
            Marks {
                stripes: Some(square((-47, 1004, 65))),
                child: Some(square((130, 1140, 1))),
                crisp: true,
            }
        );
    }

    #[test]
    fn stretched_stripes_are_not_crisp() {
        let (px, area) = screen((3, 4), 2);
        let marks = find(&px, &area);
        assert_eq!(marks.stripes, Some(square((-47, 1004, 130))));
        assert!(!marks.crisp);
    }

    #[test]
    fn a_blank_screen_has_no_marks() {
        let (_, area) = screen((0, 0), 1);
        assert_eq!(find(&vec![0; 200 * 150], &area), Marks::default());
    }
}
