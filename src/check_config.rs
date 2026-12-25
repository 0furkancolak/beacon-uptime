//! `check`: validates the configuration and the environment without using the network.

use std::path::Path;

use crate::channel::Client;
use crate::config::Config;
use crate::output;
use crate::probe::Probe;

pub fn run(path: &Path) -> Result<(), String> {
    let config = Config::load(path)?;
    let mut problems: Vec<String> = config.sites.iter().filter_map(|site| Probe::new(site).err()).collect();
    problems.extend(config.channels.iter().filter_map(|channel| Client::new(channel).err()));
    if !problems.is_empty() {
        return Err(problems.join("\nerror: "));
    }
    output::print(&format!(
        "{}: ok, {} site(s) and {} channel(s)\n",
        path.display(),
        config.sites.len(),
        config.channels.len()
    ))
}
