use super::*;

/// A directory of its own for each test, removed at the end.
struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(test_name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("beacon-uptime-{test_name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn state_path(&self) -> PathBuf {
        self.0.join("sites.state.json")
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample_state() -> SavedState {
    let since = Timestamp::from_epoch_secs(1000);
    let site = SavedSite {
        name: "home".into(),
        url: "https://example.com/".into(),
        outage: Some(Outage {
            since,
            consecutive_failures: 4,
            reason: "timed out".into(),
            notified_at: Some(since),
        }),
        history: History::default(),
        daily: DailyHistory::default(),
        outages: OutageLog::default(),
        slow_since: Some(since),
        warned_certificates: vec![since],
    };
    let notification =
        Notification { summary: "DOWN home".into(), text: "x".into(), ..Notification::default() };
    let pending = PendingNotification { channel: "ops".into(), notification };
    SavedState::new(vec![site], vec![pending])
}

#[test]
fn a_saved_state_is_read_back() {
    let directory = TestDirectory::new("round-trip");
    let file = StateFile::open(directory.state_path()).unwrap();
    assert_eq!(file.load().unwrap(), SavedState::empty());
    file.save(&sample_state()).unwrap();
    assert_eq!(file.load().unwrap(), sample_state());
}

#[test]
fn an_interrupted_save_leaves_the_old_state() {
    let directory = TestDirectory::new("interrupted");
    let file = StateFile::open(directory.state_path()).unwrap();
    file.save(&sample_state()).unwrap();
    fs::write(sibling(&directory.state_path(), "tmp"), "{\"version\":1,\"si").unwrap();
    assert_eq!(file.load().unwrap(), sample_state());
}

#[test]
fn damaged_contents_are_recognized() {
    let directory = TestDirectory::new("damaged");
    let file = StateFile::open(directory.state_path()).unwrap();
    let valid = serde_json::to_string(&sample_state()).unwrap();
    let damaged = [
        String::new(),
        valid[..valid.len() / 2].to_owned(),
        valid.replace("\"version\":1", "\"version\":2"),
        valid.replace("1000", &u64::MAX.to_string()),
        " ".repeat(MAX_FILE_BYTES as usize + 1),
    ];
    for contents in damaged {
        fs::write(directory.state_path(), &contents).unwrap();
        assert!(matches!(file.load(), Err(LoadError::Damaged)), "{:.100}", contents);
    }
}

#[test]
fn a_second_user_of_the_file_is_refused_until_the_first_is_gone() {
    let directory = TestDirectory::new("lock");
    let first = StateFile::open(directory.state_path()).unwrap();
    assert!(matches!(StateFile::open(directory.state_path()), Err(OpenError::InUse)));
    drop(first);
    assert!(StateFile::open(directory.state_path()).is_ok());
}

#[test]
fn a_site_with_another_url_is_not_restored() {
    let mut state = sample_state();
    assert!(state.take_site("home", "https://example.org/").is_none());
    assert!(state.take_site("home", "https://example.com/").is_some());
}

/// Written by the first version that kept its state.
const FIRST_VERSION_STATE: &str = r#"{"version":1,"sites":[{"name":"shop","url":"http://127.0.0.1/health",
    "outage":{"since":1798154659,"consecutive_failures":3},
    "history":[{"start":1798154100,"checks":6,"passed":3,"passed_total_ms":6}],"warned_certificates":[]}],
    "pending_notifications":[{"summary":"DOWN shop","text":"x"}]}"#;

#[test]
fn state_files_of_the_first_version_are_still_read() {
    let directory = TestDirectory::new("first-version");
    fs::write(directory.state_path(), FIRST_VERSION_STATE).unwrap();
    let mut state = load(&directory.state_path()).unwrap();
    assert_eq!(state.pending_notifications[0].channel, "telegram");
    let site = state.take_site("shop", "http://127.0.0.1/health").unwrap();
    assert_eq!(site.outage.unwrap().consecutive_failures, 3);
}
