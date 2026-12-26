//! 台本から `\![…]` で書けない名前を、読む段が落とすことの確かめ。

use super::{Instruction, ReadNote, is_reserved_command_name, parse_noted};

#[test]
fn reserved_names_are_dropped_with_a_note() {
    let cases = [
        (r"\![\f,bold,1]", r"\![\f,bold,1]"),
        (r"\![\C]", r"\![\C]"),
        (r"\![\p,2]", r"\![\p,2]"),
        (r"\![\v]", r"\![\v]"),
        (r"\![\j,http://a/]", r"\![\j,http://a/]"),
        (
            r"\![areka.prop.set,areka.boot.count,0]",
            r"\![areka.prop.set,areka.boot.count,0]",
        ),
        (r"\![areka.]", r"\![areka.]"),
        (r#"\!["\f",bold,1]"#, r"\![\f,bold,1]"),
    ];
    for (script, raw) in cases {
        let reads = parse_noted(script);
        assert_eq!(reads.len(), 1, "{script}");
        assert_eq!(
            reads[0].instruction,
            Instruction::Raw(raw.to_owned()),
            "{script}"
        );
        assert_eq!(reads[0].notes, [ReadNote::ReservedCommand], "{script}");
        assert_eq!(&script[reads[0].span.clone()], script);
    }
}

#[test]
fn canonical_spellings_read_as_before() {
    let command = |name: &str, args: &[&str]| Instruction::GenericCommand {
        name: name.to_owned(),
        raw_args: args.iter().map(|a| (*a).to_owned()).collect(),
    };
    let cases = [
        (
            r"\f[bold,1]",
            Instruction::Font {
                args: vec!["bold".into(), "1".into()],
            },
        ),
        (r"\C", Instruction::Append),
        (r"\p[2]", Instruction::SpeakerScope { n: 2 }),
        (r"\v", command(r"\v", &[])),
        (r"\j[http://a/]", command(r"\j", &["http://a/"])),
        (r"\![*]", command("*", &[])),
        (
            r"\![text,reveal,fade,150]",
            command("text", &["reveal", "fade", "150"]),
        ),
        (r"\+", command("change", &["ghost", "random"])),
        (r"\_+", command("change", &["ghost", "sequential"])),
    ];
    for (script, instruction) in cases {
        let reads = parse_noted(script);
        assert_eq!(reads.len(), 1, "{script}");
        assert_eq!(reads[0].instruction, instruction, "{script}");
        assert!(reads[0].notes.is_empty(), "{script}");
    }
}

#[test]
fn reserved_is_decided_by_the_head_of_the_name_only() {
    for name in [r"\f", r"\", "areka.", "areka.prop.set"] {
        assert!(is_reserved_command_name(name), "{name}");
    }
    for name in ["", "*", "areka", "Areka.x", " areka.x", "move", "x.areka."] {
        assert!(!is_reserved_command_name(name), "{name}");
    }
}
