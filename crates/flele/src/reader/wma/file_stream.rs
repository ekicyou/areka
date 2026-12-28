//! 開いたファイルを Media Foundation に読ませる、読み取り専用のストリーム。

#![expect(non_snake_case, reason = "SDK の名前のまま")]

use std::ffi::c_void;
use std::fs::File;
use std::os::windows::fs::FileExt;
use std::sync::{Arc, Mutex, PoisonError};

use windows_core::{HRESULT, IUnknown, implement, interface};

use crate::bindings::E_POINTER;
use crate::bindings_wma::{
    E_NOTIMPL, STATSTG, STG_E_INVALIDFUNCTION, STG_E_READFAULT, STGTY_STREAM, STREAM_SEEK_CUR,
    STREAM_SEEK_END, STREAM_SEEK_SET, ULARGE_INTEGER,
};

const S_OK: HRESULT = HRESULT(0);
const S_FALSE: HRESULT = HRESULT(1);

// 2 つの口の並びは関数の表の順なので、入れ替えない。
#[interface("0C733A30-2A1C-11CE-ADE5-00AA0044773D")]
pub(super) unsafe trait ISequentialStream: IUnknown {
    pub unsafe fn Read(&self, buffer: *mut c_void, count: u32, done: *mut u32) -> HRESULT;
    pub unsafe fn Write(&self, buffer: *const c_void, count: u32, done: *mut u32) -> HRESULT;
}

#[interface("0000000C-0000-0000-C000-000000000046")]
pub(super) unsafe trait IStream: ISequentialStream {
    pub unsafe fn Seek(&self, offset: i64, origin: u32, new_position: *mut u64) -> HRESULT;
    pub unsafe fn SetSize(&self, size: u64) -> HRESULT;
    pub unsafe fn CopyTo(
        &self,
        target: *mut c_void,
        count: u64,
        read: *mut u64,
        written: *mut u64,
    ) -> HRESULT;
    pub unsafe fn Commit(&self, flags: u32) -> HRESULT;
    pub unsafe fn Revert(&self) -> HRESULT;
    pub unsafe fn LockRegion(&self, offset: u64, count: u64, kind: u32) -> HRESULT;
    pub unsafe fn UnlockRegion(&self, offset: u64, count: u64, kind: u32) -> HRESULT;
    pub unsafe fn Stat(&self, stat: *mut STATSTG, flags: u32) -> HRESULT;
    pub unsafe fn Clone(&self, stream: *mut *mut c_void) -> HRESULT;
}

#[implement(IStream)]
struct FileStream {
    file: Arc<File>,
    position: Mutex<u64>,
    /// 途中で切れたファイルでだけ、データの塊の大きさの欄の位置と、代わりに見せる中身。
    cut_size: Option<(u64, [u8; 8])>,
}

/// `file` を先頭から読むストリーム。位置はストリームごとに持つ。
pub(super) fn file_stream(file: Arc<File>) -> IStream {
    FileStream {
        cut_size: cut_size(&file),
        file,
        position: Mutex::new(0),
    }
    .into()
}

/// データの塊の大きさがファイルの終わりを越えるとき、その欄の位置と、実際に在る分の大きさ。
/// 越えたまま見せると、ほかの読み手と並んだときに、Media Foundation が切れた所より手前で
/// `E_INVALIDARG` を返すことがある。
fn cut_size(file: &File) -> Option<(u64, [u8; 8])> {
    let size_at = |position| {
        let mut bytes = [0; 8];
        let read = file.seek_read(&mut bytes, position).ok()?;
        (read == bytes.len()).then(|| u64::from_le_bytes(bytes))
    };
    // ASF の塊は、ID が 16 バイト、続けて自分の大きさが 8 バイト。データの塊はヘッダーの塊の次に在る。
    let data = size_at(16)?;
    let field = data.checked_add(16)?;
    let size = size_at(field)?;
    let rest = file.metadata().ok()?.len().checked_sub(data)?;
    (size > rest).then(|| (field, rest.to_le_bytes()))
}

impl ISequentialStream_Impl for FileStream_Impl {
    unsafe fn Read(&self, buffer: *mut c_void, count: u32, done: *mut u32) -> HRESULT {
        let mut filled = 0;
        let result = if buffer.is_null() {
            E_POINTER
        } else {
            let buffer = buffer.cast::<u8>();
            // SAFETY: 空でない `buffer` は、呼び手が `count` バイトの書き込み先として渡し、呼び出しの間は
            // ほかから触らない。初期化されていないことがあるので、参照を作る前に 0 で埋める。
            let buffer = unsafe {
                buffer.write_bytes(0, count as usize);
                std::slice::from_raw_parts_mut(buffer, count as usize)
            };
            let mut position = self.position.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if filled == buffer.len() {
                    break S_OK;
                }
                match self.file.seek_read(&mut buffer[filled..], *position) {
                    Ok(0) => break S_FALSE,
                    Ok(read) => {
                        if let Some((field, size)) = self.cut_size {
                            let read = &mut buffer[filled..filled + read];
                            for (at, shown) in (field..).zip(size) {
                                let at = at.checked_sub(*position).map(usize::try_from);
                                if let Some(Ok(at)) = at
                                    && let Some(byte) = read.get_mut(at)
                                {
                                    *byte = shown;
                                }
                            }
                        }
                        filled += read;
                        *position += read as u64;
                    }
                    Err(_) => break STG_E_READFAULT,
                }
            }
        };
        if !done.is_null() {
            // SAFETY: 空でない `done` は、呼び手が渡した書き込み先。
            unsafe { done.write(filled as u32) };
        }
        result
    }

    unsafe fn Write(&self, _buffer: *const c_void, _count: u32, _done: *mut u32) -> HRESULT {
        E_NOTIMPL
    }
}

impl IStream_Impl for FileStream_Impl {
    unsafe fn Seek(&self, offset: i64, origin: u32, new_position: *mut u64) -> HRESULT {
        let mut position = self.position.lock().unwrap_or_else(PoisonError::into_inner);
        let base = match origin as i32 {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => *position,
            STREAM_SEEK_END => match self.file.metadata() {
                Ok(metadata) => metadata.len(),
                Err(_) => return STG_E_READFAULT,
            },
            _ => return STG_E_INVALIDFUNCTION,
        };
        // Windows のファイルの位置は `i64` なので、それを超える位置も断る。
        let Some(target) = base
            .checked_add_signed(offset)
            .filter(|&target| i64::try_from(target).is_ok())
        else {
            return STG_E_INVALIDFUNCTION;
        };
        *position = target;
        if !new_position.is_null() {
            // SAFETY: 空でない `new_position` は、呼び手が渡した書き込み先。
            unsafe { new_position.write(target) };
        }
        S_OK
    }

    unsafe fn SetSize(&self, _size: u64) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn CopyTo(
        &self,
        _target: *mut c_void,
        _count: u64,
        _read: *mut u64,
        _written: *mut u64,
    ) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn Commit(&self, _flags: u32) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn Revert(&self) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn LockRegion(&self, _offset: u64, _count: u64, _kind: u32) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn UnlockRegion(&self, _offset: u64, _count: u64, _kind: u32) -> HRESULT {
        E_NOTIMPL
    }

    unsafe fn Stat(&self, stat: *mut STATSTG, _flags: u32) -> HRESULT {
        if stat.is_null() {
            return E_POINTER;
        }
        let Ok(metadata) = self.file.metadata() else {
            return STG_E_READFAULT;
        };
        // SAFETY: 空でない `stat` は、呼び手が渡した書き込み先。
        unsafe {
            stat.write(STATSTG {
                r#type: STGTY_STREAM as u32,
                cbSize: ULARGE_INTEGER {
                    QuadPart: metadata.len(),
                },
                ..Default::default()
            });
        }
        S_OK
    }

    unsafe fn Clone(&self, _stream: *mut *mut c_void) -> HRESULT {
        E_NOTIMPL
    }
}
