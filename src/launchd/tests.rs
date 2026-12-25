use super::*;

#[test]
fn paths_are_quoted_for_the_shell_and_for_xml() {
    let token = EnvVariable::new("MY_TOKEN".into()).unwrap();
    let service = Service {
        program: "/opt/a & b/beacon",
        config: "/it's here/sites.toml",
        directory: "/it's here",
        secrets: vec![&token],
    };
    let plist = render_plist(&service);
    assert!(plist.contains(r"exec '/opt/a &amp; b/beacon' '/it'\''s here/sites.toml'</string>"), "{plist}");
    assert!(plist.contains("MY_TOKEN=\"$(security find-generic-password -s beacon-uptime -a MY_TOKEN -w)\""));
    assert!(plist.contains("<string>/it's here/beacon-uptime.events.log</string>"));
}

#[test]
fn control_characters_are_refused() {
    assert!(as_text(Path::new("/a\nb")).is_err());
}
