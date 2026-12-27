use super::{CollisionShape, ElementPath, LenderId, parse};

#[test]
fn paths_read_from_text_belong_to_the_shell_itself() {
    let shell =
        parse("surface0\n{\nelement0,overlay,a.png,0,0\ncollisionex0,R,region,m.png,1,2,3\n}\n");
    let surface = &shell.surfaces[0];
    assert_eq!(surface.elements[0].path, ElementPath::new("a.png".into()));
    assert_eq!(surface.elements[0].path.lender(), LenderId(0));
    let CollisionShape::Region(region) = &surface.collisions[0].shape else {
        panic!("{:?}", surface.collisions);
    };
    assert_eq!(region.file.as_str(), "m.png");
    assert_eq!(region.file.lender(), LenderId(0));
}

#[test]
fn lent_path_keeps_its_lender_and_differs_from_own() {
    let lent = ElementPath::lent("a.png".into(), LenderId(2));
    assert_eq!((lent.as_str(), lent.lender()), ("a.png", LenderId(2)));
    assert_ne!(lent, ElementPath::new("a.png".into()));
}
