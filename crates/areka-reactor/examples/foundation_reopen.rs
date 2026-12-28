//! 窓の土台を通して文章の窓とメニューの開閉をくり返す、`window_reopen` との比べの相手。
//!
//! 標準入力の `open`・`close` の行を土台へ渡し、標準入力が閉じたら土台を止めて終わる。
//! メニューが開くと `opened`、閉じると `closed` を標準出力へ 1 行出す。
//! 文章の窓は外から `WM_CLOSE` で閉じる。
//!
//! ```text
//! cargo run --release --manifest-path <絶対パス>\Cargo.toml -p areka-reactor --example foundation_reopen -- <text|menu>
//! ```

use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use areka_reactor::{
    Foundation, FoundationConfig, FoundationState, ItemId, MenuDescription, MenuEntry,
    MenuItemDescription, MenuLabel, NotifyIconSource, Outcome, PartDescription, PendingOutcome,
    PictureSource, PopupBounds, RuntimeCheck, ScreenPoint, StopReport, TabBody, TextTab,
    TextWindowDescription, TextWindowId, TraySource, UnusablePicture,
};

const TITLE: &str = "foundation_reopen test";
/// `window_reopen` の `text` と同じ文。
const TEXT: &str = "開閉をくり返して、閉じた窓が残すメモリを確かめる。";
const MENU_AT: ScreenPoint = ScreenPoint { x: 200, y: 200 };
const PUMP_INTERVAL: Duration = Duration::from_millis(50);
const START_LIMIT: Duration = Duration::from_secs(30);
const STOP_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
enum Content {
    Text,
    Menu,
}

struct OpenMenu {
    part: PendingOutcome,
    announced: bool,
}

fn config() -> FoundationConfig {
    FoundationConfig {
        notify_icon: NotifyIconSource {
            ico_bytes: include_bytes!("../../areka/icon/tray.ico"),
            ico_path: Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../target/window-reopen/foundation_reopen-{}.ico",
                std::process::id()
            )),
            tooltip: TITLE.to_owned(),
        },
        tray: TraySource {
            standard_icon: 1,
            decode: |_| Err("no tray icon is shown".to_owned()),
        },
        menu_pictures: PictureSource {
            resolve: |dir, _| {
                Err(UnusablePicture {
                    file: dir.to_owned(),
                    reason: "the menu has no pictures".to_owned(),
                })
            },
            decode: |_| Err("the menu has no pictures".to_owned()),
        },
        runtime_check: RuntimeCheck::Os,
        start_limit: START_LIMIT,
    }
}

fn text_window() -> TextWindowDescription {
    TextWindowDescription {
        title: TITLE.to_owned(),
        tabs: vec![TextTab {
            heading: "text".to_owned(),
            body: TabBody::Plain(TEXT.to_owned()),
            status: None,
            copy: None,
        }],
    }
}

fn menu() -> PartDescription {
    let item = |id| {
        MenuEntry::Item(MenuItemDescription {
            id: ItemId(id),
            label: MenuLabel {
                text: format!("item {id}"),
                access_key: None,
            },
            enabled: true,
            checked: false,
            icon: None,
        })
    };
    PartDescription::Menu(MenuDescription {
        entries: (1..=3).map(item).collect(),
        bounds: PopupBounds::WorkArea,
    })
}

fn drive(
    foundation: &mut Foundation,
    content: Content,
    lines: &Receiver<String>,
) -> Result<(), String> {
    let mut open_menu: Option<OpenMenu> = None;
    loop {
        match lines.recv_timeout(PUMP_INTERVAL) {
            Ok(line) => match (line.trim(), content, &open_menu) {
                ("open", Content::Text, _) => {
                    foundation.show_text_window(TextWindowId(1), text_window());
                }
                ("open", Content::Menu, None) => {
                    open_menu = Some(OpenMenu {
                        part: foundation.open(MENU_AT, menu()),
                        announced: false,
                    });
                }
                ("close", Content::Menu, Some(menu)) => foundation.close(&menu.part),
                (other, ..) => eprintln!("ignored: {other}"),
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        foundation.pump(Instant::now());
        if !matches!(
            foundation.state(),
            FoundationState::Starting | FoundationState::Usable
        ) {
            return Err(format!("foundation: {:?}", foundation.state()));
        }
        if let Some(menu) = &mut open_menu {
            if !menu.announced && menu.part.opened() {
                menu.announced = true;
                println!("opened");
            }
            match menu.part.take() {
                None => {}
                Some(Outcome::Dismissed | Outcome::Selected(_)) => {
                    println!("closed");
                    open_menu = None;
                }
                Some(other) => return Err(format!("menu: {other:?}")),
            }
        }
    }
}

fn main() -> ExitCode {
    let content = match std::env::args().nth(1).as_deref() {
        Some("text") => Content::Text,
        Some("menu") => Content::Menu,
        _ => {
            eprintln!("usage: foundation_reopen <text|menu>");
            return ExitCode::from(2);
        }
    };
    let (sender, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    let mut foundation = Foundation::start(config());
    let result = drive(&mut foundation, content, &lines);
    let stopped = foundation.stop(STOP_LIMIT);
    if let Err(reason) = &result {
        eprintln!("{reason}");
    }
    if let StopReport::TimedOut { .. } = stopped {
        eprintln!("stop: {stopped:?}");
        return ExitCode::FAILURE;
    }
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
