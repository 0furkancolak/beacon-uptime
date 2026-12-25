//! Draws the live screen.

use std::collections::VecDeque;
use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Cell, List, Paragraph, Row, Table, TableState};

use super::Update;
use crate::alert::format_duration;
use crate::overview::{OutageOverview, Overview, SiteOverview, format_percent, format_response};

#[cfg(test)]
mod tests;

const MAX_MESSAGES: usize = 200;
const MAX_OUTAGES: usize = 50;
const GRAPH_WIDTH: usize = 30;
const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const FAILED_CHECK: char = '×';
const HEADER: [&str; 8] = ["SITE", "STATUS", "TIME", "RESPONSE TIMES", "UP 24H", "UP 7D", "UP 30D", "DETAIL"];
const COLUMN_WIDTHS: [Constraint; HEADER.len()] = [
    Constraint::Min(12),
    Constraint::Length(11),
    Constraint::Length(9),
    Constraint::Length(GRAPH_WIDTH as u16),
    Constraint::Length(8),
    Constraint::Length(8),
    Constraint::Length(8),
    Constraint::Fill(1),
];

#[derive(Default)]
pub struct View {
    overview: Option<Overview>,
    /// Newest first.
    messages: VecDeque<String>,
    table_state: TableState,
}

impl View {
    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Overview(overview) => self.overview = Some(overview),
            Update::Message(message) => {
                self.messages.push_front(message);
                self.messages.truncate(MAX_MESSAGES);
            }
        }
    }

    pub fn select_next(&mut self) {
        self.table_state.select_next();
    }

    pub fn select_previous(&mut self) {
        self.table_state.select_previous();
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let layout = Layout::vertical([
            Constraint::Fill(3),
            Constraint::Fill(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ]);
        let [sites, outages, messages, help] = layout.areas(frame.area());
        self.draw_sites(frame, sites);
        self.draw_outages(frame, outages);
        self.draw_messages(frame, messages);
        frame.render_widget(Paragraph::new("q quit   ↑/↓ scroll").style(Color::DarkGray), help);
    }

    fn draw_sites(&mut self, frame: &mut Frame, area: Rect) {
        let sites = self.overview.as_ref().map_or(&[][..], |overview| &overview.sites);
        let time = self.overview.as_ref().map(|overview| format!(" {} ", overview.at)).unwrap_or_default();
        let table = Table::new(sites.iter().map(site_row), COLUMN_WIDTHS)
            .header(Row::new(HEADER).style(Modifier::BOLD))
            .row_highlight_style(Modifier::REVERSED)
            .block(Block::bordered().title(" beacon-uptime ").title(Line::from(time).right_aligned()));
        frame.render_stateful_widget(table, area, &mut self.table_state);
    }

    fn draw_outages(&self, frame: &mut Frame, area: Rect) {
        let lines: Vec<String> = match &self.overview {
            Some(overview) if !overview.outages.is_empty() => overview
                .outages
                .iter()
                .take(MAX_OUTAGES)
                .map(|outage| outage_line(outage, overview))
                .collect(),
            _ => vec!["none recorded".into()],
        };
        frame.render_widget(List::new(lines).block(Block::bordered().title(" Recent outages ")), area);
    }

    fn draw_messages(&self, frame: &mut Frame, area: Rect) {
        let messages = self.messages.iter().map(String::as_str);
        frame.render_widget(List::new(messages).block(Block::bordered().title(" Messages ")), area);
    }
}

fn site_row(site: &SiteOverview) -> Row<'_> {
    Row::new([
        Cell::from(site.label.as_str()),
        Cell::from(site.status.to_uppercase()).style(status_style(site.status)),
        Cell::from(format_response(site.response_time)),
        Cell::from(graph(&site.recent_responses)),
        Cell::from(format_percent(site.uptime_24h)),
        Cell::from(format_percent(site.uptime_7d)),
        Cell::from(format_percent(site.uptime_30d)),
        Cell::from(site.detail.as_str()),
    ])
}

fn status_style(status: &str) -> Style {
    match status {
        "up" => Color::Green.into(),
        "failing" => Color::Yellow.into(),
        "down" => Style::from(Color::Red).add_modifier(Modifier::BOLD),
        _ => Color::DarkGray.into(),
    }
}

fn outage_line(outage: &OutageOverview, overview: &Overview) -> String {
    let duration = format_duration(outage.duration(overview.at));
    let suffix = if outage.until.is_none() { " (still down)" } else { "" };
    format!("{}  {duration:>9}  {}  {}{suffix}", outage.since, outage.site, outage.reason)
}

/// The newest responses, scaled so that the slowest visible one gets the highest bar.
fn graph(responses: &[Option<Duration>]) -> String {
    let visible = &responses[responses.len().saturating_sub(GRAPH_WIDTH)..];
    let slowest_ms = visible.iter().flatten().map(Duration::as_millis).max().unwrap_or_default();
    let symbol = |response: &Option<Duration>| match response {
        None => FAILED_CHECK,
        Some(time) => bar(time.as_millis(), slowest_ms),
    };
    visible.iter().map(symbol).collect()
}

fn bar(response_ms: u128, slowest_ms: u128) -> char {
    let highest = BARS.len() - 1;
    let level = (response_ms * highest as u128).checked_div(slowest_ms).unwrap_or_default();
    BARS[usize::try_from(level).unwrap_or(highest).min(highest)]
}
