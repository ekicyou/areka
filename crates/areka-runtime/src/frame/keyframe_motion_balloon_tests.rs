//! バルーンの切り替えで 1em が変わったフレームに、動きが頭へ戻らず新しい 1em の値と余白になり、
//! 台本の `\b` と `\f[height]` ではどちらも変わらないこと（窓は出さない・GPU の装置を使う）。
//!
//! シェルは `lean`。赤は 4 秒で 0 から -0.5em へ動いて止まる（1em が 16 なら 1 秒に 2 px、32 なら 4 px）。白は px で動き、4 秒ごとに繰り返す。

use areka_emo_text::actor::spawn_emo_text;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::seat_windows::seat_state;
use areka_sakura::sysvar::SystemVarSnapshot;
use dola::cue::{ActorKey, CuePlayer};

use super::*;
use crate::frame::balloon_target;
use crate::spine::pump_until_idle;
use crate::switch_assets::{SwitchBuildRequest, build_swap};

/// 名前・作者の DPI・面 0 の字の大きさ。どれも面 2 の字の大きさは 48。
/// 1em（字の大きさ × 96 ÷ DPI）は、`small` と `small_fine` が 16、`large` と `large_fine` が 32。
const BALLOONS: [(&str, u16, u32); 4] = [
    ("small", 96, 16),
    ("large", 96, 32),
    ("small_fine", 192, 32),
    ("large_fine", 192, 64),
];

/// 1em が 16 と 32 のときの、`lean` の余白。
const SMALL: [i32; 4] = [8, 0, 7, 0];
const LARGE: [i32; 4] = [16, 0, 7, 0];

fn balloon_dir(fixture: &Fixture, name: &str) -> PathBuf {
    fixture.ghost().join("balloon").join(name)
}

/// `lean` のゴーストをバルーン `balloon` で起こし、面 0 を出した最初のフレーム（0 秒）まで進める。
fn leaning(balloon: &str) -> Desktop {
    let fixture = shells();
    for (name, dpi, height) in BALLOONS {
        let dir = balloon_dir(&fixture, name);
        std::fs::create_dir_all(&dir).expect("フォルダを作る");
        let descript = format!("charset,UTF-8\ndpi,{dpi}\nfont.height,{height}\n");
        std::fs::write(dir.join("descript.txt"), descript).expect("設定を書く");
        for side in ["s", "k"] {
            for face in [0, 2] {
                let picture = image::RgbaImage::from_pixel(200, 100, image::Rgba([255; 4]));
                let path = dir.join(format!("balloon{side}{face}.png"));
                picture.save(path).expect("絵を書く");
            }
            let path = dir.join(format!("balloon{side}2s.txt"));
            std::fs::write(path, "charset,UTF-8\nfont.height,48\n").expect("設定を書く");
        }
    }
    let dir = balloon_dir(&fixture, balloon);
    let mut desktop = Desktop::with_balloon("lean", fixture, dir);
    desktop.say(FIRST, "0");
    desktop.frame(0);
    desktop
}

impl Desktop {
    /// [`Self::ask_shell`] のバルーンの版。
    fn ask_balloon(&mut self, name: &str, secs: u32) {
        let dir = balloon_dir(&self.fixture, name);
        let request = SwitchBuildRequest::Balloon {
            dir: dir.clone(),
            compose_mode: ComposeMode::U8,
            scopes: vec![0, 1],
        };
        let built = build_swap(&request).expect("差し替えの資産を組める");
        self.ask(SkinKind::Balloon, &dir, built, secs);
    }

    /// 2 つのスコープの赤が `red`、白が `white` に在り、余白が `margin` である。窓の立つ矩形は動かない。
    fn assert_both(&mut self, red: i32, white: i32, margin: [i32; 4], case: &str) {
        let seen = dots([&format!("red@{red}"), &format!("white@{white}")], margin);
        for scope in [0, 1] {
            assert_eq!(self.seen(FIRST, scope), seen, "{case}: スコープ {scope}");
            let standing = self.standing(scope);
            let size = (standing.right - standing.left, standing.bottom);
            assert_eq!(size, (16, 1444), "{case}: スコープ {scope}");
        }
    }

    /// `script` を再生し、文字の合図を `secs` 秒のフレームで届くところまで進める。
    pub(super) fn speak(&mut self, script: &str, secs: u32) {
        let compiled = areka_sakura::compile(
            &areka_parsers::sakura::parse(script),
            &SystemVarSnapshot::default(),
        );
        let sheet = compiled.sheet.with_absolute_start_time(self.at(secs - 1));
        let mut player = CuePlayer::from_sheet(&sheet).expect("起点を刻んだ台本");
        let wiring = in_seat_map::<RuntimeWiring>(&self.world, FIRST).expect("結線");
        let (text, _actor) = spawn_emo_text(Rc::clone(wiring.runtime()));
        player.register_sink(Box::new(self.voices[&FIRST].sink.clone()));
        player.register_sink(Box::new(text));
        player.tick(self.at(secs));
        assert!(player.is_completed(), "台本が終わる");
        pump_until_idle();
    }

    /// `script` を再生し、表示の指令 `commands` 個と文字の合図を、`secs` 秒のフレームで届ける。
    fn play(&mut self, script: &str, commands: usize, secs: u32) {
        self.speak(script, secs);
        self.deliver(FIRST, commands);
        self.frame(secs);
    }

    /// スコープ 0 のバルーンに出ている面と、次に書く字の大きさ。
    fn balloon_text(&self) -> (Option<u32>, f32) {
        let wiring = in_seat_map::<RuntimeWiring>(&self.world, FIRST).expect("結線");
        let runtime = wiring.runtime().borrow();
        let text = runtime.state().actor_state(&ActorKey::from("0"));
        let height = text.expect("文字の状態").current_look().height;
        let face = wiring.presenter().current_surface_id(balloon_target(0));
        (face, height)
    }
}

/// 止まった後の赤は、広がった余白の左の端にちょうど収まる。
#[test]
fn a_wider_em_moves_the_value_and_widens_the_margin_once_without_starting_over() {
    for wide in ["large", "large_fine"] {
        let mut desktop = leaning("small");
        desktop.assert_both(0, 18, SMALL, wide);
        desktop.frame(1);
        desktop.assert_both(-2, 19, SMALL, wide);

        desktop.ask_balloon(wide, 2);
        desktop.assert_both(-4, 20, SMALL, wide);
        desktop.deliver(FIRST, 2);
        desktop.frame(3);
        assert!(!desktop.switching(), "{wide}: 切り替えを終えた");
        desktop.assert_both(-12, 21, LARGE, wide);
        for (secs, white) in [(4, 18), (5, 19), (6, 20)] {
            desktop.frame(secs);
            desktop.assert_both(-16, white, LARGE, wide);
        }
    }
}

/// 余白は狭めず、元の 1em へ戻っても変わらない。
#[test]
fn a_narrower_em_moves_the_value_and_keeps_the_margin() {
    for narrow in ["small", "small_fine"] {
        let mut desktop = leaning("large");
        desktop.assert_both(0, 18, LARGE, narrow);
        desktop.ask_balloon(narrow, 1);
        desktop.assert_both(-4, 19, LARGE, narrow);
        desktop.deliver(FIRST, 2);
        desktop.frame(2);
        desktop.assert_both(-4, 20, LARGE, narrow);
        desktop.frame(3);
        desktop.assert_both(-6, 21, LARGE, narrow);

        desktop.ask_balloon("large", 4);
        desktop.assert_both(-8, 18, LARGE, narrow);
        desktop.deliver(FIRST, 2);
        for (secs, white) in [(5, 19), (6, 20)] {
            desktop.frame(secs);
            desktop.assert_both(-16, white, LARGE, narrow);
        }
    }
}

#[test]
fn a_balloon_with_the_same_em_changes_nothing() {
    let mut desktop = leaning("small");
    desktop.assert_both(0, 18, SMALL, "最初のフレーム");
    desktop.ask_balloon("small_fine", 1);
    desktop.assert_both(-2, 19, SMALL, "頼んだフレーム");
    desktop.deliver(FIRST, 2);
    desktop.frame(2);
    assert!(!desktop.switching(), "切り替えを終えた");
    desktop.assert_both(-4, 20, SMALL, "切り替えたフレーム");
    desktop.frame(3);
    desktop.assert_both(-6, 21, SMALL, "次のフレーム");
}

/// seriko は置き換えを 1 つのスコープずつ送る。1em は、2 つとも届いて切り替えを終えたフレームで揃って変わる。
#[test]
fn scopes_replaced_in_consecutive_frames_change_their_em_together() {
    let mut desktop = leaning("small");
    desktop.ask_balloon("large", 1);
    desktop.deliver(FIRST, 1);
    desktop.frame(2);
    assert!(desktop.switching(), "もう片方を待つ");
    desktop.assert_both(-4, 20, SMALL, "片方だけ");
    desktop.deliver(FIRST, 1);
    desktop.frame(3);
    assert!(!desktop.switching(), "切り替えを終えた");
    desktop.assert_both(-12, 21, LARGE, "2 つとも");
    desktop.frame(4);
    desktop.assert_both(-16, 18, LARGE, "次のフレーム");
}

/// 字の大きさは切り替えを終えたフレームで全部のスコープが替わる。置き換えの届いたスコープから先に、
/// 作者の DPI だけを新しい方で読んではならない。
#[test]
fn the_font_height_and_the_author_dpi_change_in_the_same_frame() {
    for (from, to) in [("small_fine", "small"), ("small", "small_fine")] {
        let case = format!("{from} から {to}");
        let mut desktop = leaning(from);
        desktop.ask_balloon(to, 1);
        desktop.assert_both(-2, 19, SMALL, &case);
        desktop.deliver(FIRST, 1);
        desktop.frame(2);
        assert!(desktop.switching(), "{case}: もう片方を待つ");
        desktop.assert_both(-4, 20, SMALL, &case);
        desktop.deliver(FIRST, 1);
        desktop.frame(3);
        assert!(!desktop.switching(), "{case}: 切り替えを終えた");
        desktop.assert_both(-6, 21, SMALL, &case);
        desktop.frame(4);
        desktop.assert_both(-8, 18, SMALL, &case);
    }
}

/// シェルの切り替えはバルーンの設定ファイルを読み直すが、出ているバルーンは読み込んだときのまま。
#[test]
fn a_shell_switch_keeps_the_em_of_the_loaded_balloon_when_its_file_was_edited() {
    let mut desktop = leaning("small_fine");
    desktop.assert_both(0, 18, SMALL, "最初のフレーム");
    let balloon_dir = desktop.balloon.clone();
    let descript = "charset,UTF-8\ndpi,96\nfont.height,32\n";
    std::fs::write(balloon_dir.join("descript.txt"), descript).expect("設定を書き換える");
    let request = SwitchBuildRequest::Shell {
        ghost_root: desktop.fixture.ghost(),
        folder: "lean".into(),
        balloon_dir,
        compose_mode: ComposeMode::U8,
        scopes: vec![0, 1],
        roots: desktop.fixture.roots(),
    };
    let built = build_swap(&request).expect("差し替えの資産を組める");
    let dir = desktop.fixture.ghost().join("shell").join("lean");
    desktop.ask(SkinKind::Shell, &dir, built, 1);
    desktop.assert_both(-2, 19, SMALL, "頼んだフレーム");
    desktop.deliver(FIRST, 2);
    for (secs, red, white) in [(2, 0, 18), (3, -2, 19), (4, -4, 20)] {
        desktop.frame(secs);
        assert!(!desktop.switching(), "差し替えを終えた");
        desktop.assert_both(red, white, SMALL, "シェルだけを替えた");
    }
    let basis = seat_state::<DefaultPlacementBasis>(&desktop.world, FIRST);
    let author_dpi = basis.expect("標準の位置の材料").balloon.author_dpi;
    assert_eq!(author_dpi, 192, "位置も、読み込んだときの作者の DPI で解く");
}

#[test]
fn another_face_or_font_height_from_a_script_changes_neither_the_value_nor_the_margin() {
    let mut desktop = leaning("small");
    assert_eq!(desktop.balloon_text().0, Some(0), "前提");
    desktop.assert_both(0, 18, SMALL, "最初のフレーム");
    desktop.play(r"\0\b[2]あ", 1, 1);
    assert_eq!(desktop.balloon_text(), (Some(2), 48.0), "前提");
    desktop.assert_both(-2, 19, SMALL, "面を替えたフレーム");
    // 文字の出たバルーンが見えたので、seriko が出番の返事を 1 つ出す。
    desktop.deliver(FIRST, 1);
    desktop.frame(2);
    desktop.assert_both(-4, 20, SMALL, "面を替えた次");

    desktop.play(r"\0\f[height,40]あ", 0, 3);
    assert_eq!(desktop.balloon_text(), (Some(2), 40.0), "前提");
    desktop.assert_both(-6, 21, SMALL, "字を大きくしたフレーム");
    desktop.frame(4);
    desktop.assert_both(-8, 18, SMALL, "字を大きくした次");

    // 切り替えた先でも面 2 のまま、1em は面 0 の定義から決まる。
    desktop.ask_balloon("large", 5);
    desktop.assert_both(-8, 19, SMALL, "頼んだフレーム");
    desktop.deliver(FIRST, 2);
    desktop.frame(6);
    assert_eq!(desktop.balloon_text().0, Some(2), "前提");
    desktop.assert_both(-16, 20, LARGE, "切り替えたフレーム");
}
