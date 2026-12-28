//! 番号として読めない見出しと別名の行き先、`:` の入ったパスの読みを、残ったものと崩れの文言の写しで固定する。

use super::{Shell, ShellIssue, parse_alias_file, parse_all};

fn aliases(shell: &[super::SurfaceAlias]) -> impl Iterator<Item = String> + '_ {
    (shell.iter()).map(|a| format!("{} {:?} {:?}", a.key.as_str(), a.owner, a.ids))
}

fn issues(issues: &[ShellIssue], file: &str) -> Vec<String> {
    (issues.iter())
        .map(|i| format!("{} {}", i.severity(), i.message_in(file)))
        .collect()
}

fn braces(shell: &Shell) -> Vec<String> {
    let own = shell.surfaces.iter().map(|s| ("", &s.targets, &s.elements));
    let appended = (shell.appends.iter()).map(|a| ("append ", &a.targets, &a.elements));
    own.chain(appended)
        .map(|(kind, targets, elements)| {
            let elements: Vec<String> = (elements.iter())
                .map(|e| format!("{}={}@{},{}", e.layer, e.path.as_str(), e.x, e.y))
                .collect();
            format!("{kind}{targets:?} {}", elements.join(" "))
        })
        .collect()
}

#[test]
fn unreadable_headings_and_alias_targets_are_dropped_with_one_issue_each() {
    let text = parse_all(
        r#"descript
{
version,1
}
surface0
{
element0,overlay,C:\a.png,1,2
element1,base,C:/b.png,3,4
}
surface abc
{
element0,overlay,a.png,0,0
name,読まれない名前
}
surfaceabc
{
element0,overlay,a.png,0,0
}
surface1,abc,3-x
{
element0,overlay,b.png,0,0
name,笑顔
}
surface.append abc
{
element1,overlay,a.png,0,0
}
surface.append1,!abc
{
element1,overlay,c.png,0,0
}
sakura.surface.alias
{
照れ,[abc]
怒り,[abc,1,x]
困り,abc
空,[]
9,[1],abc
}
"#,
    );
    let mut got = braces(&text.shell);
    got.extend(aliases(&text.shell.aliases));
    got.extend(issues(&text.issues, "surfaces.txt"));
    let got = got.join("\n");
    assert_eq!(
        got,
        r#"[Single(0)] 0=C:\a.png@1,2 1=C:/b.png@3,4
[Single(1)] 0=b.png@0,0
append [Single(1)] 1=c.png@0,0
笑顔 SurfaceName [1]
照れ Character(0) []
怒り Character(0) [1]
困り Character(0) []
空 Character(0) []
9 Character(0) [1]
WARN shell: surfaces.txt のブレス `surface abc` の ` abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `surfaceabc` の `abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `surface1,abc,3-x` の `abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `surface1,abc,3-x` の `3-x` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `surface.append abc` の ` abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `surface.append1,!abc` の `!abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `sakura.surface.alias` の `x` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした
WARN shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした"#,
        "{got}"
    );
}

/// alias.txt の別名も同じ読み方で、同じ文言（ファイルの名前だけが違う）を残す。
#[test]
fn alias_file_drops_unreadable_targets_the_same_way() {
    let file = parse_alias_file("kero.surface.alias\n{\n照れ,[abc]\n怒り,[abc,1]\n}\n");
    let mut got: Vec<String> = aliases(&file.aliases).collect();
    got.extend(issues(&file.issues, "alias.txt"));
    let got = got.join("\n");
    assert_eq!(
        got,
        r#"照れ Character(1) []
怒り Character(1) [1]
WARN shell: alias.txt のブレス `kero.surface.alias` の `abc` は番号が読めないので飛ばした
WARN shell: alias.txt のブレス `kero.surface.alias` の `abc` は番号が読めないので飛ばした"#,
        "{got}"
    );
}
