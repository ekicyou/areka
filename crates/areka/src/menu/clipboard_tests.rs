//! クリップボードへの書き込みの決定論テスト。実際のクリップボードには触れない。

use super::*;
use crate::menu::{desk, use_write_clipboard_for_test};

#[derive(Resource, Default)]
struct Written(Vec<String>);

fn record(world: &mut World, text: &str) -> Result<()> {
    world
        .get_resource_or_init::<Written>()
        .0
        .push(text.to_owned());
    Ok(())
}

#[test]
fn desk_holds_the_production_writer() {
    let mut world = World::new();
    let installed = desk(&mut world).write_clipboard;
    assert!(std::ptr::fn_addr_eq(installed, write as WriteClipboard));
}

#[test]
fn replaced_writer_receives_the_text() {
    let mut world = World::new();
    use_write_clipboard_for_test(&mut world, record);

    let write_clipboard = desk(&mut world).write_clipboard;
    write_clipboard(&mut world, "一行目\n二行目").unwrap();

    assert_eq!(world.resource::<Written>().0, ["一行目\n二行目"]);
}

#[test]
fn write_without_the_owner_window_is_an_error() {
    let error = write(&mut World::new(), "書かれない").unwrap_err();
    assert_eq!(error.code(), E_FAIL);
}

#[test]
fn memory_holds_terminated_utf16() {
    let memory = OwnedMemory::with_text("あ𠮟a").unwrap();
    // SAFETY: `memory` は有効な塊で、書いた 5 要素だけを、ロックが続く間に読む。
    let units = unsafe {
        let units = GlobalLock(memory.0).cast::<u16>();
        assert!(!units.is_null());
        let copy = std::slice::from_raw_parts(units, 5).to_vec();
        let _ = GlobalUnlock(memory.0);
        copy
    };
    assert_eq!(units, [0x3042, 0xD842, 0xDF9F, 0x0061, 0]);
}

#[test]
fn open_is_retried_until_it_succeeds() {
    let mut calls = 0;
    let opened = open_with_retry(|| {
        calls += 1;
        if calls < 5 {
            Err(E_FAIL.into())
        } else {
            Ok(())
        }
    });
    assert!(opened.is_ok());
    assert_eq!(calls, 5);
}

#[test]
fn open_gives_up_after_five_tries() {
    let mut calls = 0;
    let opened = open_with_retry(|| {
        calls += 1;
        Err(E_FAIL.into())
    });
    assert_eq!(opened.unwrap_err().code(), E_FAIL);
    assert_eq!(calls, 5);
}
