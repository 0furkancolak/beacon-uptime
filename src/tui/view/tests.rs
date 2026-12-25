use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::*;
use crate::clock::Timestamp;

fn site(label: &str, status: &'static str) -> SiteOverview {
    SiteOverview {
        label: label.into(),
        address: "https://example.com/".into(),
        status,
        response_time: Some(Duration::from_millis(42)),
        recent_responses: vec![Some(Duration::from_millis(10)), None, Some(Duration::from_millis(80))],
        uptime_24h: Some(66.66),
        uptime_7d: Some(99.0),
        uptime_30d: None,
        detail: "HTTP 500, expected 200".into(),
    }
}

fn overview(sites: Vec<SiteOverview>) -> Overview {
    let outage = OutageOverview {
        site: "web/shop".into(),
        since: Timestamp::from_epoch_secs(1000),
        until: None,
        reason: "timed out".into(),
    };
    Overview { at: Timestamp::from_epoch_secs(1065), sites, outages: vec![outage] }
}

fn draw(view: &mut View, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| view.draw(frame)).unwrap();
    terminal.backend().to_string()
}

#[test]
fn sites_outages_and_messages_are_shown() {
    let mut view = View::default();
    view.apply(Update::Overview(overview(vec![site("web/shop", "down")])));
    view.apply(Update::Message("notification sent: DOWN web/shop".into()));

    let screen = draw(&mut view, 140, 24);

    let row = screen.lines().find(|line| line.contains("66.66%")).unwrap();
    for part in ["web/shop", "DOWN", "42 ms", "▁×█", "99.00%", "HTTP 500, expected 200"] {
        assert!(row.contains(part), "{part} is missing in {row}");
    }
    assert!(screen.contains("1m 5s  web/shop  timed out (still down)"), "{screen}");
    assert!(screen.contains("notification sent: DOWN web/shop"), "{screen}");
}

#[test]
fn the_selection_scrolls_to_sites_that_do_not_fit() {
    let mut view = View::default();
    view.apply(Update::Overview(overview((0..50).map(|n| site(&format!("site-{n}-"), "up")).collect())));
    assert!(!draw(&mut view, 140, 20).contains("site-30-"));
    for _ in 0..31 {
        view.select_next();
    }
    assert!(draw(&mut view, 140, 20).contains("site-30-"));
}

#[test]
fn tiny_terminals_and_missing_data_do_not_panic() {
    let mut view = View::default();
    draw(&mut view, 1, 1);
    view.apply(Update::Overview(overview(vec![site("a", "up")])));
    draw(&mut view, 10, 3);
    draw(&mut view, 1, 1);
}

#[test]
fn the_graph_shows_the_newest_results() {
    let mut responses = vec![Some(Duration::from_millis(1000)); 5];
    responses.extend(vec![Some(Duration::from_millis(10)); GRAPH_WIDTH]);
    assert_eq!(graph(&responses), "█".repeat(GRAPH_WIDTH));
    assert_eq!(graph(&[Some(Duration::ZERO)]), "▁");
    assert_eq!(graph(&[]), "");
}
