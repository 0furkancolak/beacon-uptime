use super::*;

fn parse_args(args: &[&str]) -> Result<Command, String> {
    parse(args.iter().map(OsString::from))
}

fn check_once(format: Format, html_path: Option<&str>) -> Command {
    Command::CheckOnce { config_path: "sites.toml".into(), format, html_path: html_path.map(PathBuf::from) }
}

#[test]
fn a_path_alone_starts_watching() {
    assert_eq!(parse_args(&["sites.toml"]), Ok(Command::Watch("sites.toml".into(), View::Tables)));
}

#[test]
fn once_is_accepted_on_either_side_of_the_path() {
    let expected = Ok(check_once(Format::Table, None));
    assert_eq!(parse_args(&["--once", "sites.toml"]), expected);
    assert_eq!(parse_args(&["sites.toml", "--once"]), expected);
}

#[test]
fn json_is_only_accepted_with_once() {
    let expected = Ok(check_once(Format::Json, None));
    assert_eq!(parse_args(&["--once", "--json", "sites.toml"]), expected);
    assert!(parse_args(&["--json", "sites.toml"]).unwrap_err().contains("needs --once"));
}

#[test]
fn help_and_version_need_no_path() {
    assert_eq!(parse_args(&["--help"]), Ok(Command::Help));
    assert_eq!(parse_args(&["-V"]), Ok(Command::Version));
}

#[test]
fn invalid_arguments_are_rejected() {
    assert!(parse_args(&[]).unwrap_err().contains("missing configuration file"));
    assert!(parse_args(&["--twice", "a.toml"]).unwrap_err().contains("unknown option"));
    assert!(parse_args(&["a.toml", "b.toml"]).unwrap_err().contains("only one"));
}

#[test]
fn test_notify_takes_an_optional_channel() {
    let command = |channel: Option<&str>| {
        Ok(Command::TestNotify { config_path: "a.toml".into(), channel: channel.map(String::from) })
    };
    assert_eq!(parse_args(&["test-notify", "a.toml"]), command(None));
    assert_eq!(parse_args(&["test-notify", "a.toml", "ops"]), command(Some("ops")));
    assert!(parse_args(&["test-notify"]).is_err());
    assert!(parse_args(&["test-notify", "a.toml", "--json"]).is_err());
}

#[test]
fn the_live_screen_cannot_be_combined_with_once() {
    assert_eq!(parse_args(&["--tui", "a.toml"]), Ok(Command::Watch("a.toml".into(), View::LiveScreen)));
    assert!(parse_args(&["--tui", "--once", "a.toml"]).is_err());
    assert!(parse_args(&["--once", "--tui", "a.toml"]).is_err());
    assert!(parse_args(&["--tui", "--json", "a.toml"]).is_err());
}

#[test]
fn a_status_page_is_written_with_once() {
    let expected = Ok(check_once(Format::Table, Some("a.html")));
    assert_eq!(parse_args(&["--once", "--html", "a.html", "sites.toml"]), expected);
    assert!(parse_args(&["--html", "a.html", "sites.toml"]).unwrap_err().contains("needs --once"));
    assert!(parse_args(&["sites.toml", "--once", "--html"]).unwrap_err().contains("file name"));
}
