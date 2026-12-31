//! 誤りの種類を、呼び手が型で見分けられること。

use std::io::ErrorKind;

use nicxlive::{
    Error, HostError, ParamValue, Renderer, RendererConfig, TextureDesc, TextureHandle, TextureHost,
};

use crate::common::{CountingHost, model, runtime_lock};
use crate::test_model::small_model;

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 4,
    viewport_height: 4,
};

fn renderer() -> Renderer<CountingHost> {
    Renderer::new(CONFIG, CountingHost::default()).unwrap()
}

/// テクスチャを作れないホスト。
struct Failing;

impl TextureHost for Failing {
    fn create(&mut self, _: &TextureDesc) -> Result<TextureHandle, HostError> {
        Err(std::io::Error::from(ErrorKind::OutOfMemory).into())
    }

    fn update(
        &mut self,
        _: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> Result<(), HostError> {
        unreachable!("nothing was created")
    }

    fn release(&mut self, _: TextureHandle) {
        unreachable!("nothing was created")
    }
}

#[test]
fn bad_argument() {
    let _lock = runtime_lock();
    let error = renderer().begin_frame(0, 4).unwrap_err();
    assert!(
        matches!(error, Error::InvalidArgument { what } if !what.is_empty()),
        "{error:?}"
    );
}

#[test]
fn broken_bytes_are_a_failure_of_nicxlive() {
    let _lock = runtime_lock();
    let mut renderer = renderer();
    let with_body = |length: u32, body: &[u8]| {
        let mut bytes = b"TRNSRTS\0".to_vec();
        bytes.extend(length.to_be_bytes());
        bytes.extend(body);
        bytes
    };
    let mut cut = small_model(1, &[]);
    cut.truncate(cut.len() - 20);
    for (shape, bytes) in [
        ("garbage", vec![0xA5; 64]),
        (
            "body that is not JSON",
            with_body(4, b"oopsTEX_SECT\0\0\0\0"),
        ),
        ("length past the end", with_body(u32::MAX, b"{}")),
        ("texture cut short", cut),
    ] {
        let loaded = renderer.load_bytes(&bytes).map(drop);
        assert!(
            matches!(
                &loaded,
                Err(Error::Native { op: "nicx_puppet_load_memory", message }) if !message.is_empty()
            ),
            "{shape}: {loaded:?}"
        );
        assert!(renderer.puppet().is_none(), "{shape}");
    }
    renderer.load_bytes(&model("empty08.inx")).unwrap();
}

#[test]
fn failure_of_the_host_keeps_its_own_type() {
    let _lock = runtime_lock();
    let mut renderer = Renderer::new(CONFIG, Failing).unwrap();
    let error = renderer.begin_frame(4, 4).unwrap_err();
    assert!(
        matches!(&error, Error::Host(source)
            if source.downcast_ref::<std::io::Error>().map(std::io::Error::kind)
                == Some(ErrorKind::OutOfMemory)),
        "{error:?}"
    );
}

#[test]
fn only_the_clean_up_is_left_after_a_failure_of_the_host() {
    let _lock = runtime_lock();
    let mut renderer = Renderer::new(CONFIG, Failing).unwrap();
    renderer.begin_frame(4, 4).unwrap_err();
    let error = renderer.begin_frame(4, 4).unwrap_err();
    assert!(matches!(error, Error::Poisoned), "{error:?}");
    renderer.close().map(drop).unwrap();
}

#[test]
fn wrong_order_of_calls() {
    let _lock = runtime_lock();
    let error = renderer().tick(0.0).unwrap_err();
    assert!(
        matches!(error, Error::CallOrder { op: "Renderer::tick", state } if !state.is_empty()),
        "{error:?}"
    );
}

#[test]
fn name_that_is_not_in_the_table() {
    let _lock = runtime_lock();
    let mut renderer = renderer();
    let mut puppet = renderer.load_bytes(&model("empty08.inx")).unwrap();
    let error = puppet
        .set_by_name("no such name", ParamValue::Scalar(0.0))
        .unwrap_err();
    assert!(
        matches!(&error, Error::UnknownParameter { name } if name == "no such name"),
        "{error:?}"
    );
}

#[test]
fn call_again_from_inside_the_command_window() {
    let _lock = runtime_lock();
    let mut renderer = renderer();
    renderer.begin_frame(4, 4).unwrap();
    renderer.tick(0.0).unwrap();
    let error = renderer
        .with_commands(|_, _| Renderer::new(CONFIG, CountingHost::default()).map(drop))
        .unwrap()
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Reentrant {
                op: "Renderer::new"
            }
        ),
        "{error:?}"
    );
}

#[test]
fn another_thread() {
    let _lock = runtime_lock();
    let _renderer = renderer();
    let error = std::thread::spawn(|| Renderer::new(CONFIG, CountingHost::default()).map(drop))
        .join()
        .unwrap()
        .unwrap_err();
    assert!(matches!(error, Error::OtherThread), "{error:?}");
}
