use super::test_support::assert_types;
use crate::resolve::test_support::Crate;

#[test]
fn function_pointers_are_hooks() {
    let yes = [
        "fn()",
        "fn(u8, &str) -> Vec<u8>",
        "for<'b> fn(&'b u8) -> &'b u8",
        "unsafe fn()",
        "extern \"C\" fn(u8)",
        "extern fn(u8)",
        "for<'b> unsafe extern \"system\" fn(&'b u8)",
    ];
    let no = ["u8", "F", "Option<F>", "*const u8", "*mut fn()", "!"];
    assert_types(&[], "", &yes, &no);
}

#[test]
fn closure_objects_are_hooks() {
    let yes = [
        "Box<dyn Fn()>",
        "Arc<dyn Fn(u8) -> Box<dyn Any> + Send + Sync + 'static>",
        "Box<dyn FnMut(&mut World)>",
        "Box<dyn FnOnce() + Send>",
        "Box<dyn Send + Fn()>",
        "Rc<dyn for<'b> Fn(&'b u8) -> &'b u8>",
        "Box<dyn std::ops::Fn()>",
        "Box<dyn ::core::ops::FnMut()>",
        "Box<dyn (Fn()) + Send>",
        "&'a (dyn Fn() + Sync)",
        "Mutex<Option<Box<dyn Fn()>>>",
    ];
    let no = [
        "Box<dyn Any + Send>",
        "Box<dyn Iterator<Item = fn()>>",
        "Box<dyn Handler<dyn Fn()>>",
        "Box<dyn own::Fn>",
        "Box<dyn AsRef<u8> + 'static>",
    ];
    let own = "mod own { pub trait Fn {} }";
    assert_types(&[], own, &yes, &no);
}

#[test]
fn references_slices_arrays_and_tuples_are_opened() {
    let yes = [
        "&fn()",
        "&'static fn()",
        "&'a mut fn()",
        "&'a [fn()]",
        "[fn(); 4]",
        "[Option<fn()>; { 1 + 2 }]",
        "(u8, fn())",
        "(fn(), u8,)",
        "(fn())",
        "Vec<(&'static str, Map<u8, u8>, fn())>",
    ];
    let no = ["&'a mut u8", "&[u8]", "[u8; 4]", "()", "(u8, (u8, F))"];
    assert_types(&[], "", &yes, &no);
}

#[test]
fn every_wrapper_is_opened() {
    let yes = [
        "Option<fn()>",
        "Vec<fn()>",
        "VecDeque<fn()>",
        "Box<fn()>",
        "Rc<fn()>",
        "Arc<fn()>",
        "Weak<fn()>",
        "Pin<fn()>",
        "Cell<fn()>",
        "RefCell<fn()>",
        "OnceCell<fn()>",
        "Mutex<fn()>",
        "RwLock<fn()>",
        "OnceLock<fn()>",
        "LazyLock<fn()>",
        "HashMap<u8, fn()>",
        "BTreeMap<fn(), u8>",
        "HashSet<fn()>",
        "BTreeSet<fn()>",
        "ManuallyDrop<fn()>",
        "SyncCell<fn()>",
        "std::sync::Arc<fn()>",
        "::std::sync::Arc<fn()>",
        "Option::<fn()>",
        "Arc<Mutex<Vec<fn()>>>",
    ];
    let no = [
        "Vec<u8>",
        "Vec",
        "PhantomData<fn()>",
        "Result<fn(), u8>",
        "Cow<'a, fn()>",
    ];
    assert_types(&[], "", &yes, &no);
}

#[test]
fn queue_ends_are_not_opened() {
    let before = "use std::sync::mpsc::{self, Sender}; type Boxed = Box<dyn FnOnce() + Send>;";
    let no = [
        "mpsc::Receiver<Boxed>",
        "Sender<Boxed>",
        "std::sync::mpsc::SyncSender<fn()>",
        "Mutex<mpsc::Receiver<Boxed>>",
        "Option<JoinHandle<Boxed>>",
    ];
    assert_types(&[], before, &["Boxed"], &no);
}

#[test]
fn wrappers_are_known_by_their_path_not_by_their_spelling() {
    let before = "use std::sync::Arc as Shared; use std::sync::mpsc::Receiver as Option;
        use std::cell; use own::Cell; mod passed { pub use std::rc::Rc; }
        mod own { pub struct Cell<T>(T); pub struct Vec<T>(T); pub enum Rc<T> { A(T) } }
        mod made { build! { Mutex } pub mod Pin {} } use made::Mutex;
        mod open { pub use bevy_ecs::prelude::*; }";
    let yes = [
        "Shared<fn()>",
        "cell::Cell<fn()>",
        "Vec<fn()>",
        "passed::Rc<fn()>",
        "open::SyncCell<fn()>",
    ];
    let no = [
        "Option<fn()>",
        "Cell<fn()>",
        "own::Vec<fn()>",
        "own::Rc<fn()>",
        "Mutex<fn()>",
        "made::Pin<fn()>",
    ];
    assert_types(&[], before, &yes, &no);
}

#[test]
fn aliases_are_opened_where_they_are_written() {
    let before = "mod near { type Inner = fn(); pub type Wake = Option<Inner>; pub type Size = u8;
            pub mod deep { pub type Up = Box<super::Wake>; } }
        use near::{Wake, Size as Alias, deep}; type Inner = u8; type Pair = (u8, Wake);";
    let yes = [
        "Wake",
        "near::Wake",
        "crate::near::Wake",
        "Vec<Wake>",
        "deep::Up",
        "Pair",
    ];
    assert_types(&[], before, &yes, &["Inner", "Alias"]);
}

#[test]
fn aliases_of_other_crates_are_opened() {
    let base: Crate<'_> = (
        "base",
        "",
        &[
            (
                "src/lib.rs",
                "mod seam; pub use seam::Paint as Draw; pub mod kinds { pub type Count = u8; }",
            ),
            (
                "src/seam.rs",
                "use std::sync::Arc; type Job = dyn Fn(u8) + Send; pub type Paint = Arc<Job>;",
            ),
        ],
    );
    let low: Crate<'_> = (
        "low",
        "base = { path = \"../base\" }\n",
        &[("src/lib.rs", "pub use base::Draw; pub use base::kinds;")],
    );
    let yes = ["Draw", "Option<low::Draw>", "base::Draw"];
    let no = ["low::kinds::Count", "Paint", "base::seam::Paint"];
    assert_types(&[base, low], "use low::Draw;", &yes, &no);
}

#[test]
fn an_unrelated_alias_of_the_same_name_is_not_opened() {
    let before = "mod other { pub type Receiver = fn(); pub type Command = fn(); }
        mod plain { pub struct Command; }
        use std::sync::mpsc::{self, Receiver}; use plain::Command;";
    let yes = ["other::Receiver", "other::Command"];
    let no = ["Receiver", "mpsc::Receiver<u8>", "Command", "Vec<Command>"];
    assert_types(&[], before, &yes, &no);
}

#[test]
fn alias_arguments_are_judged_where_they_are_passed() {
    let before = "mod near { type Local = u8; pub type Maybe<T> = Option<T>;
            pub type Second<'b, A, const N: usize, B> = (&'b [u8; N], Vec<B>);
            pub type Twice<T> = Maybe<Maybe<T>>; pub type Dropped<T> = Vec<Local>;
            pub type Taking<T> = fn(T); pub type Swap<A, B> = Second<'static, B, 1, A>;
            pub type Named<Local> = Option<Local>; pub type Queue<T> = Receiver<T>;
            pub type Own<Vec> = Option<Vec>; }
        use near::*; type Local = fn();";
    let yes = [
        "Maybe<fn()>",
        "Maybe<Local>",
        "Maybe<Maybe<fn()>>",
        "Twice<Local>",
        "Second<'a, u8, 3, fn()>",
        "Swap<fn(), u8>",
        "Taking<u8>",
        "Named<fn()>",
        "Own<fn()>",
    ];
    let no = [
        "Maybe<u8>",
        "Maybe<F>",
        "Maybe",
        "Twice<u8>",
        "Second<'a, fn(), 3, u8>",
        "Swap<u8, fn()>",
        "Dropped<fn()>",
        "Queue<fn()>",
    ];
    assert_types(&[], before, &yes, &no);
}

#[test]
fn alias_rings_stop() {
    let before = "type A = Option<B>; type B = Vec<A>; type Me = Me;
        type Grow<T> = Vec<Grow<Option<T>>>; type Mixed = (Mixed, fn());
        type Keep<T> = (Keep<T>, T);";
    let yes = ["Mixed", "Keep<fn()>"];
    let no = ["A", "B", "Me", "Grow<fn()>", "Keep<A>"];
    assert_types(&[], before, &yes, &no);
}

#[test]
fn an_alias_chosen_by_a_condition_counts_when_any_production_form_is_a_hook() {
    let before = "#[cfg(windows)] type Job = u8; #[cfg(not(windows))] type Job = fn();
        #[cfg(test)] type Seam = fn(); #[cfg(not(test))] type Seam = u8;";
    assert_types(&[], before, &["Job"], &["Seam"]);
}
