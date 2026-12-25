use super::test_support::{bundles, hooks};
use crate::resolve::test_support::Crate;

const ON_LOW: &str = "low = { path = \"../low\" }\n";

fn last(files: &[(&str, &str)]) -> Vec<String> {
    bundles(&hooks(&[("last", "", files)]))
}

#[test]
fn bundles_carry_their_place_and_the_hooks_in_written_order() {
    let low: Crate<'_> = (
        "low",
        "",
        &[
            ("src/lib.rs", "mod session;"),
            (
                "src/session.rs",
                "use bevy_ecs::prelude::*;\n\n#[derive(Default, Resource)]\npub struct Session {\n    \
                 pub wake: Option<fn(u8) -> u8>,\n    count: u32,\n    \
                 pub(crate) begin: fn(),\n    r#type: Box<dyn Fn() + Send>,\n}\n\
                 pub mod inner {\n    #[derive(bevy_ecs::prelude::Resource)]\n    \
                 struct Query(u8, pub fn());\n}\n",
            ),
        ],
    );
    let quiet: Crate<'_> = ("quiet", "", &[("src/lib.rs", "pub struct Plain(fn());")]);
    let last: Crate<'_> = (
        "last",
        ON_LOW,
        &[("src/lib.rs", "#[derive(Resource)] struct Top { a: fn() }")],
    );
    let found = hooks(&[low, quiet, last]);
    let mut lines = bundles(&found);
    lines.sort();
    assert_eq!(
        lines,
        [
            "last:: Top = a",
            "low::session Session = wake begin type",
            "low::session::inner Query = 1",
        ]
    );
    let session = found.bundles.iter().find(|row| row.name == "Session");
    let session = session.unwrap();
    assert_eq!(session.file, "crates/low/src/session.rs");
    assert_eq!(session.line, 4);
    // クレートは名前の順（last・low・quiet）に並ぶ。
    assert_eq!(found.crate_hooks, [1, 4, 0]);
}

#[test]
fn only_resources_are_bundles() {
    let text = "#[derive(Clone, Component)] struct Part { a: fn() }
        struct Plain { a: fn() }
        #[derive(Resource)] struct Empty { a: u8 }
        #[derive(Resource)] struct Unit;
        #[derive(Resource)] struct Gates { entries: Vec<Plain> }
        #[derive(Resource)] enum Choice { A(fn()) }
        #[derive(Resource)] struct Real { a: fn() }";
    assert_eq!(last(&[("src/lib.rs", text)]), ["last:: Real = a"]);
}

#[test]
fn an_impl_makes_the_struct_its_path_points_at_a_resource() {
    let files = [
        (
            "src/lib.rs",
            "mod parts; mod other;
             use parts::{Named as Local, Both};
             impl Resource for Local {}
             impl bevy_ecs::prelude::Resource for crate::parts::Generic<u8> {}
             impl Resource for Both {}",
        ),
        (
            "src/parts.rs",
            "pub struct Named { a: fn() }
             pub struct Generic<T> { b: fn(T) }
             #[derive(Resource)] pub struct Both { c: fn() }
             pub struct Local { d: fn() }",
        ),
        ("src/other.rs", "pub struct Named { e: fn() }"),
    ];
    let mut lines = last(&files);
    lines.sort();
    assert_eq!(
        lines,
        [
            "last::parts Both = c",
            "last::parts Generic = b",
            "last::parts Named = a",
        ]
    );
}

#[test]
fn an_impl_written_for_tests_makes_no_resource() {
    let files = [
        (
            "src/lib.rs",
            "mod parts; #[cfg(test)] mod tests; #[cfg(test)] impl Resource for parts::A {}",
        ),
        (
            "src/parts.rs",
            "pub struct A(pub fn()); pub struct B(pub fn());",
        ),
        ("src/tests.rs", "impl Resource for crate::parts::B {}"),
    ];
    assert_eq!(last(&files), [""; 0]);
}

#[test]
fn test_structs_and_test_fields_are_left_out() {
    let files = [
        (
            "src/lib.rs",
            "#[cfg(test)] mod tests;
             #[cfg(test)] #[derive(Resource)] struct InTest { a: fn() }
             #[cfg(feature = \"test-support\")] #[derive(Resource)] struct Support { a: fn() }
             #[derive(Resource)] struct Real(#[cfg(test)] fn(), #[cfg(windows)] fn());
             #[derive(Resource)] struct OnlySeam { #[cfg(test)] a: fn() }",
        ),
        ("src/tests.rs", "#[derive(Resource)] struct Far { a: fn() }"),
        (
            "tests/run.rs",
            "#[derive(Resource)] struct Outer { a: fn() }",
        ),
    ];
    assert_eq!(last(&files), ["last:: Real = 1"]);
}

#[test]
fn a_file_shared_by_two_trees_is_counted_once() {
    let files = [
        ("src/lib.rs", "mod shared;"),
        (
            "src/main.rs",
            "mod shared; impl Resource for shared::ByMain {} fn main() {}",
        ),
        (
            "src/shared.rs",
            "#[derive(Resource)] pub struct Derived(fn()); pub struct ByMain(fn());",
        ),
    ];
    assert_eq!(
        last(&files),
        ["last::shared Derived = 0", "last::shared ByMain = 0"]
    );
}
