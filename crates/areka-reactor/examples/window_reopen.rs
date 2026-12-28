//! `windows-reactor` だけで窓の開閉をくり返す、メモリの増えの最小の再現。
//!
//! 標準入力の `open` の行ごとに確かめの窓を 1 つ開き、標準入力が閉じたら終わる。
//! 窓は外から `WM_CLOSE` で閉じる。`text-strip` の窓は、開いて少しするとタイトルバーを宣言から外し、
//! 標準出力へ `stripped` の行を出す。
//!
//! ```text
//! cargo run --release --manifest-path <絶対パス>\Cargo.toml -p areka-reactor --example window_reopen -- <blank|text|text-os-caption|text-strip|list>
//! ```

use std::time::Duration;

use windows_reactor::{
    App, Border, ComboBox, Component, ComponentContext, ComponentTimer, Grid, PointerEventInfo,
    RoutedCallback, TextBlock, View, ViewContext, WindowVisuals,
};

const CONTROL_TITLE: &str = "window_reopen control";
const TEST_TITLE: &str = "window_reopen test";
const TEXT: &str = "開閉をくり返して、閉じた窓が残すメモリを確かめる。";
/// `text-strip` の窓を作ってから、タイトルバーを外すまで。
const STRIP_AFTER: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
enum Content {
    Blank,
    Text,
    TextOsCaption,
    TextStrip,
    List,
}

enum Message {
    Open,
    End,
}

struct Control;

impl Component for Control {
    type Input = Content;
    type Message = Message;

    fn create(_: &Content, context: &ComponentContext<Self>) -> Self {
        let completion = context.completion();
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                if line.trim() == "open" && !completion.clone().complete(Message::Open) {
                    return;
                }
            }
            let _ = completion.complete(Message::End);
        });
        Self
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Open => assert!(context.open_window::<Test>(*context.input())),
            // Closing only this window would leave the process waiting for open test windows.
            Message::End => std::process::exit(0),
        }
    }

    fn view(&self, _: &Content, context: &mut ViewContext<Self>) -> View {
        context.window_title(CONTROL_TITLE);
        context.window_visuals(WindowVisuals::new().client_size(320.0, 80.0));
        "stdin: open".into()
    }
}

struct Test {
    stripped: bool,
    _strip: Option<ComponentTimer>,
}

impl Component for Test {
    type Input = Content;
    type Message = ();

    fn create(content: &Content, context: &ComponentContext<Self>) -> Self {
        Self {
            stripped: false,
            _strip: (*content == Content::TextStrip).then(|| context.set_timeout(STRIP_AFTER, ())),
        }
    }

    fn update(&mut self, (): (), _: &ComponentContext<Self>) {
        self.stripped = true;
    }

    fn view(&self, content: &Content, context: &mut ViewContext<Self>) -> View {
        context.window_visuals(WindowVisuals::new().client_size(720.0, 640.0));
        let text = || TextBlock::new().text(TEXT);
        match content {
            Content::Blank => context.window_frame(TEST_TITLE, Border::new()),
            Content::Text => context.window_frame(TEST_TITLE, text()),
            Content::TextOsCaption => {
                context.window_title(TEST_TITLE);
                text().into()
            }
            Content::TextStrip if self.stripped => {
                context.window_title(TEST_TITLE);
                // Runs after the declaration without the title bar reached the native window.
                context.use_effect("stripped", (), || {
                    println!("stripped");
                    None
                });
                // Upstream panics when the kind of the root changes, so the grid of `window_frame` stays.
                Grid::new().children((text(),)).into()
            }
            Content::TextStrip => context.window_frame(TEST_TITLE, text()),
            Content::List => context.window_frame(TEST_TITLE, wrapped_list()),
        }
    }
}

struct Released;

impl Drop for Released {
    fn drop(&mut self) {
        println!("released");
    }
}

fn wrapped_list() -> Border {
    let released = Released;
    Border::new()
        .on_pointer_entered(RoutedCallback::new(move |_: PointerEventInfo| {
            let _held = &released;
            false
        }))
        .content(
            ComboBox::new()
                .items_source(["100%", "150%", "200%"])
                .selected_index(0),
        )
}

fn main() -> windows_core::Result<()> {
    let content = match std::env::args().nth(1).as_deref() {
        Some("blank") => Content::Blank,
        Some("text") => Content::Text,
        Some("text-os-caption") => Content::TextOsCaption,
        Some("text-strip") => Content::TextStrip,
        Some("list") => Content::List,
        _ => {
            eprintln!("usage: window_reopen <blank|text|text-os-caption|text-strip|list>");
            std::process::exit(2);
        }
    };
    App::run_component::<Control>(content)
}
