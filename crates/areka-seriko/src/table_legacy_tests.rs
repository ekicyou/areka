//! 旧 SERIKO 1.x の書式で書いたシェルが、新しい書式の同じ中身と同じ表になることの檻。

use crate::test_support::table_of;

// ukadoc: https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#caption_seriko-redefine
// 正典の旧定義の例は `2pattern6,101,70,overlay,0,0` と書くが、新定義の例と前後のコマは 200,100 に置く。
// 誤記として新定義に合わせた。
const LEGACY: &str = "surface1
{
0interval,rarely
0pattern0,0,0,alternativestart,[1,2]

1interval,never
1pattern0,101,70,overlay,200,100
1pattern1,102,70,overlay,200,100
1pattern2,101,70,overlay,200,100
1pattern3,-1,70,overlay,0,0

2interval,never
2pattern0,101,70,overlay,200,100
2pattern1,102,70,overlay,200,100
2pattern2,101,70,overlay,200,100
2pattern3,-1,70,overlay,0,0
2pattern4,101,70,overlay,200,100
2pattern5,102,70,overlay,200,100
2pattern6,101,70,overlay,200,100
2pattern7,-1,70,overlay,0,0
}
";

const MODERN: &str = "descript
{
version,1
}
surface1
{
animation0.interval,rarely
animation0.pattern0,alternativestart,(1,2)

animation1.interval,never
animation1.pattern0,overlay,101,700,200,100
animation1.pattern1,overlay,102,700,200,100
animation1.pattern2,overlay,101,700,200,100
animation1.pattern3,overlay,-1,700,0,0

animation2.interval,never
animation2.pattern0,overlay,101,700,200,100
animation2.pattern1,overlay,102,700,200,100
animation2.pattern2,overlay,101,700,200,100
animation2.pattern3,overlay,-1,700,0,0
animation2.pattern4,overlay,101,700,200,100
animation2.pattern5,overlay,102,700,200,100
animation2.pattern6,overlay,101,700,200,100
animation2.pattern7,overlay,-1,700,0,0
}
";

#[test]
fn canon_legacy_and_modern_examples_make_the_same_table() {
    let legacy = table_of(LEGACY);
    let modern = table_of(MODERN);
    assert_eq!(legacy.animations(1).len(), 3);
    assert_eq!(legacy.animations(1), modern.animations(1));
}
