use super::test_support::assert_uses;

const MODULES: usize = 20;

/// 全部のモジュールが互いを `*` で開き、名前を付けた `use` が輪になるクレート。
fn ring() -> String {
    let mut source = String::new();
    for at in 0..MODULES {
        let next = (at + 1) % MODULES;
        source += &format!("pub mod m{at} {{ ");
        for other in (0..MODULES).filter(|&other| other != at) {
            source += &format!("pub use super::m{other}::*; ");
        }
        source += &format!("pub use super::m{next}::Lost; pub use super::m{next} as hop; ");
        source += &match at + 1 {
            MODULES => "pub struct Kept; ".to_owned(),
            _ => format!("pub use super::m{next}::Kept; "),
        };
        source += "} ";
    }
    source
}

#[test]
fn mutual_globs_with_a_ring_of_named_uses_end() {
    let ring = ring();
    let last = MODULES - 1;
    assert_uses(
        &[
            ("ring", "", &[("src/lib.rs", &ring)]),
            (
                "last",
                "ring = { path = \"../ring\" }",
                &[(
                    "src/lib.rs",
                    "use ring::m0::{Kept, Lost, Gone}; use ring::m5::Lost as L; use ring::m7::Kept as K;",
                )],
            ),
        ],
        &[
            &format!("[ring] ring::m0 -> item ring::m{last}::Kept"),
            "[ring] ring::m0 -> missing ring::m0::Lost",
            "[ring] ring::m0 -> missing ring::m0::Gone",
            "[ring] ring::m5 -> missing ring::m5::Lost",
            &format!("[ring] ring::m7 -> item ring::m{last}::Kept"),
        ],
    );
}

#[test]
fn a_long_chain_of_heads_named_by_uses_ends() {
    let ring = ring();
    let mut source = "use ring::m0 as h0; ".to_owned();
    let mut expected = vec!["[ring] ring -> module ring::m0".to_owned()];
    for at in 0..MODULES {
        source += &format!("use h{at}::hop as h{}; ", at + 1);
        let route = "::hop".repeat(at);
        let module = (at + 1) % MODULES;
        expected.push(format!("[ring] ring::m0{route} -> module ring::m{module}"));
    }
    source += &format!("use h{MODULES}::{{Kept, Lost}};");
    let route = "::hop".repeat(MODULES);
    expected.push(format!(
        "[ring] ring::m0{route} -> item ring::m{}::Kept",
        MODULES - 1
    ));
    expected.push(format!("[ring] ring::m0{route} -> missing ring::m0::Lost"));
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_uses(
        &[
            ("ring", "", &[("src/lib.rs", &ring)]),
            (
                "last",
                "ring = { path = \"../ring\" }",
                &[("src/lib.rs", &source)],
            ),
        ],
        &expected,
    );
}

#[test]
fn a_ring_of_many_names_ends_without_going_as_deep_as_the_ring() {
    const NAMES: usize = 60;
    let mut source = String::new();
    for at in 0..MODULES {
        source += &format!("pub mod m{at} {{ ");
        for name in 0..NAMES {
            source += &match at + 1 {
                MODULES => format!("pub use super::m0::N{} as N{name}; ", (name + 1) % NAMES),
                next => format!("pub use super::m{next}::N{name}; "),
            };
        }
        source += "} ";
    }
    assert_uses(
        &[
            ("ring", "", &[("src/lib.rs", &source)]),
            (
                "last",
                "ring = { path = \"../ring\" }",
                &[("src/lib.rs", "use ring::m0::N0; use ring::m3::N7;")],
            ),
        ],
        &[
            "[ring] ring::m0 -> missing ring::m0::N0",
            "[ring] ring::m3 -> missing ring::m3::N7",
        ],
    );
}
