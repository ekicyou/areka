//! モデルの置き場・直列の錠・数えるホストなど、テストが共に使う物。

pub mod raw;

use std::cell::Cell;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use nicxlive::{
    HostError, Renderer, RendererConfig, TextureDesc, TextureHandle, TextureHost, TextureStats,
};

/// 実行時は 1 つのスレッドが持つので、Renderer を作るテストは 1 本ずつ回す。Renderer より先に取る。
pub fn runtime_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// このプロセスだけのフォルダ。テストが失敗しても消える。
pub struct TempFolder(pub PathBuf);

impl TempFolder {
    /// `name` は、テストごとに変える。
    pub fn new(name: &str) -> Self {
        let name = format!("{name}-{}", std::process::id());
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 作成と解放を数えるホスト。写しは同じ数を見る。ハンドルは作った順の番号で、1 から始まる。
#[derive(Clone, Default)]
pub struct CountingHost(Rc<Cell<TextureStats>>);

impl CountingHost {
    pub fn stats(&self) -> TextureStats {
        self.0.get()
    }

    /// `self` のほかに写しが残っているか。
    pub fn is_shared(&self) -> bool {
        Rc::strong_count(&self.0) > 1
    }
}

impl TextureHost for CountingHost {
    fn create(&mut self, _: &TextureDesc) -> Result<TextureHandle, HostError> {
        let mut stats = self.0.get();
        stats.created += 1;
        stats.current += 1;
        self.0.set(stats);
        let number = usize::try_from(stats.created)?;
        Ok(TextureHandle::new(NonZeroUsize::try_from(number)?))
    }

    fn update(
        &mut self,
        _: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> Result<(), HostError> {
        Ok(())
    }

    fn release(&mut self, _: TextureHandle) {
        let mut stats = self.0.get();
        stats.released += 1;
        stats.current -= 1;
        self.0.set(stats);
    }
}

/// モデルを読んだ Renderer。
pub fn loaded(name: &str) -> Renderer<CountingHost> {
    let config = RendererConfig {
        viewport_width: 320,
        viewport_height: 240,
    };
    let mut renderer = Renderer::new(config, CountingHost::default()).unwrap();
    renderer.load_bytes(&model(name)).unwrap();
    renderer
}

/// モデルの中身。取り寄せたモデルが無いか、一覧と大きさが違えば、取り寄せのコマンドを示して失敗する。
pub fn model(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if name == "empty08.inx" {
        return std::fs::read(root.join("vendors/puppet_models").join(name)).unwrap();
    }
    let shelf = std::env::var_os("NICXLIVE_TEST_MODELS")
        .map_or_else(|| root.join("target/puppet-models"), PathBuf::from);
    fetched_model(&shelf, name).unwrap_or_else(|reason| panic!("{reason}"))
}

/// 絵を全部 2x1 に替えたモデル。絵の復号が無いので速く読める。ノードもパラメータも元のままである。
pub fn model_with_tiny_textures(name: &str) -> Vec<u8> {
    // An uncompressed TGA of 2x1 with 32 bits per pixel, after its length and its kind.
    const TEXTURE: [u8; 31] = [
        0, 0, 0, 26, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5,
        8,
    ];
    let mut model = model(name);
    let json = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let textures = 12 + json + 8;
    assert_eq!(model[textures - 8..textures], *b"TEX_SECT");
    let count = u32::from_be_bytes(model[textures..textures + 4].try_into().unwrap());
    model.truncate(textures + 4);
    model.extend(TEXTURE.repeat(count as usize));
    model
}

fn fetched_model(shelf: &Path, name: &str) -> Result<Vec<u8>, String> {
    let list = include_str!("../../../../../vendors/puppet_models/models.tsv");
    let listed: usize = list
        .lines()
        .map(|row| row.split('\t').collect::<Vec<_>>())
        .find(|row| row[0] == name)
        .unwrap_or_else(|| panic!("{name} is not in models.tsv"))[1]
        .parse()
        .unwrap();
    let path = shelf.join(name);
    let problem = match std::fs::read(&path) {
        Ok(bytes) if bytes.len() == listed => return Ok(bytes),
        Ok(bytes) => format!("{} bytes, but models.tsv lists {listed}", bytes.len()),
        Err(error) => error.to_string(),
    };
    Err(format!(
        "{}: {problem}\nfetch the models: pwsh -NoProfile -File tools/puppet-model-fetch.ps1",
        path.display()
    ))
}

#[test]
fn every_model_is_on_the_shelf() {
    for name in [
        "empty08.inx",
        "ada-static.inx",
        "Arch Chan Model.inp",
        "Aka.inx",
        "Midori.inx",
    ] {
        assert!(model(name).starts_with(b"TRNSRTS\0"), "{name}");
    }
}

#[test]
fn missing_or_cut_model_fails_with_the_fetch_command() {
    let shelf = TempFolder::new("puppet-model-shelf");
    std::fs::write(shelf.0.join("Aka.inx"), b"TRNSRTS\0").unwrap();
    for (name, problem) in [
        ("Aka.inx", "8 bytes, but models.tsv lists 17731911"),
        ("Midori.inx", "Midori.inx: "),
    ] {
        let reason = fetched_model(&shelf.0, name).unwrap_err();
        assert!(reason.contains(problem), "{reason}");
        assert!(reason.contains("tools/puppet-model-fetch.ps1"), "{reason}");
    }
}
