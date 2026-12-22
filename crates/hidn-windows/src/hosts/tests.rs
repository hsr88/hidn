use super::*;
const ID: &str = "0123456789abcdef0123456789abcdef";
fn targets() -> Sites {
    ["x.test".parse().unwrap()].into()
}

#[test]
fn lossless_encodings_newlines_and_external_comments() -> Result<()> {
    let text = "# Hidn appended nothing\n127.0.0.1 localhost\r\n# Łódź";
    for original in [
        Vec::new(),
        text.as_bytes().to_vec(),
        b"#\xff\n#\xfa".to_vec(),
        [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat(),
        "\u{feff}"
            .encode_utf16()
            .chain(text.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect(),
        "\u{feff}"
            .encode_utf16()
            .chain(text.encode_utf16())
            .flat_map(u16::to_be_bytes)
            .collect(),
    ] {
        let first = Hosts::parse(&original)?.render(ID, &targets())?;
        let locked = Hosts::parse(&first)?;
        assert_eq!(locked.sites, targets());
        assert_eq!(locked.render(ID, &targets())?, first);
        assert!(
            locked
                .render("11111111111111111111111111111111", &Sites::new())
                .is_err()
        );
        assert_eq!(locked.render(ID, &Sites::new())?, original);
    }
    Ok(())
}
#[test]
fn rejects_broken_markers_duplicates_and_foreign_rules_inside() {
    let valid =
        String::from_utf8(Hosts::parse(&[]).unwrap().render(ID, &targets()).unwrap()).unwrap();
    for edit in [
        valid.replace("BEGIN", "begin"),
        valid.replace("END", "stop"),
        valid.replace("BEGIN", "END"),
        valid.replace(":: x.test", ":: y.test"),
        valid.replace(":: x.test", ""),
        valid.replace("# END", "127.0.0.1 other.test\r\n# END"),
        valid.replace("# END", "0.0.0.0 x.test\r\n:: x.test\r\n# END"),
        format!("{valid}{valid}"),
        format!("# END HIDN {ID}"),
        "# BEGIN HIDN".into(),
    ] {
        assert!(Hosts::parse(edit.as_bytes()).is_err(), "{edit}");
    }
}
#[test]
fn conflicts_include_ipv6_aliases_and_ignore_comments() -> Result<()> {
    let hosts = Hosts::parse(b"# 0.0.0.0 other.test\n::1 foo X.TEST. # hello\n127.0.0.2 x.test\n")?;
    assert_eq!(hosts.conflicts(&targets()), 1);
    assert!(hosts.render(ID, &targets()).is_err());
    assert!(hosts.render(ID, &["other.test".parse()?].into()).is_ok());
    Ok(())
}
