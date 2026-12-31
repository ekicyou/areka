# nicxlive

Safe Rust API for [nicxlive](https://github.com/nijigenerate/nicxlive), a C++ runtime that animates 2D puppets
in the INP and INX formats.

You load a puppet, move its parameters and advance it by the elapsed time. Each frame gives you a list of drawing
commands with their vertices, and your own code draws them. **This crate draws nothing and creates no GPU
resources.** It asks a [`TextureHost`](https://docs.rs/nicxlive/latest/nicxlive/trait.TextureHost.html), which you
write, to create, fill and release the textures.

## Example

Load a puppet, advance it by one frame and count the commands:

```rust,no_run
use std::num::NonZeroUsize;

use nicxlive::{
    Command, HostError, Renderer, RendererConfig, TextureDesc, TextureHandle, TextureHost,
};

/// Only numbers the textures. A real host keeps a GPU texture for each number.
struct Numbers(usize);

impl TextureHost for Numbers {
    fn create(&mut self, _desc: &TextureDesc) -> Result<TextureHandle, HostError> {
        self.0 += 1;
        Ok(TextureHandle::new(NonZeroUsize::try_from(self.0)?))
    }

    fn update(
        &mut self,
        _handle: TextureHandle,
        _pixels: &[u8],
        _width: u32,
        _height: u32,
        _channels: u32,
    ) -> Result<(), HostError> {
        Ok(())
    }

    fn release(&mut self, _handle: TextureHandle) {}
}

fn main() -> nicxlive::Result<()> {
    let config = RendererConfig {
        viewport_width: 800,
        viewport_height: 600,
    };
    let mut renderer = Renderer::new(config, Numbers(0))?;
    renderer.load_file("puppet.inx")?;

    renderer.begin_frame(800, 600)?;
    renderer.tick(1.0 / 60.0)?;
    let (commands, parts) = renderer.with_commands(|frame, _host| {
        let parts = frame
            .commands()
            .filter(|command| matches!(command, Command::DrawPart(_)));
        (frame.len(), parts.count())
    })?;
    println!("{commands} commands, {parts} of them draw a part");
    Ok(())
}
```

The [crate documentation](https://docs.rs/nicxlive) explains the steps of a frame and the rules for textures,
threads and several puppets.

## Requirements

The [`nicxlive-sys`](https://crates.io/crates/nicxlive-sys) crate builds the bundled nicxlive sources and links
them statically. Besides Rust, you need only a C++20 compiler; its README lists which one for each target.

On Windows, a PC that runs your program also needs the Visual C++ Redistributable, unless you build with
`-C target-feature=+crt-static`. The README of `nicxlive-sys` has the details.

## Supported targets

`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. Other targets may or may not
work; nothing is promised for them.

## License

The code of this crate is under the MIT license (`LICENSE-MIT`). A program that uses it also contains the code
bundled in `nicxlive-sys`, which has more licenses; that crate lists them and includes their texts.

This crate exists thanks to these projects:

- nicxlive, the runtime: <https://github.com/nijigenerate/nicxlive>
- nijilive, the D library that nicxlive is a port of: <https://github.com/nijigenerate/nijilive>
- Inochi2D, the original project, named in the copyright notice of nicxlive: <https://github.com/Inochi2D/inochi2d>
