use chrono::{DateTime, Local};

use super::crawl_queue::{CrawlJobState, CrawlingOrder};

/// Bounded read-only projection of crawl progress for the UI. The crawler
/// service owns the authoritative queue and full job state.
#[derive(Debug, Clone)]
pub struct CrawlView {
    pub remaining: usize,
    pub crawled: usize,
    pub order: CrawlingOrder,
    pub min_level: u32,
    pub max_level: u32,
    pub only_in_guild: bool,
    pub has_lvl_skipped: bool,
    pub has_guild_skipped: bool,
    pub invalid_accounts: Vec<String>,
    pub last_update: DateTime<Local>,
}

impl CrawlView {
    pub fn from_job(job: &CrawlJobState) -> Self {
        Self {
            remaining: job.que.count_remaining(),
            crawled: job.hof.read().unwrap().player_info.len(),
            order: job.que.order,
            min_level: job.que.min_level,
            max_level: job.que.max_level,
            only_in_guild: job.que.only_in_guild,
            has_lvl_skipped: !job.que.lvl_skipped_accounts.is_empty(),
            has_guild_skipped: !job.que.guild_skipped_accounts.is_empty(),
            invalid_accounts: job.que.invalid_accounts.clone(),
            last_update: job.last_update,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{
        core::{
            crawl_queue::WorkerQue,
            hof::{CharacterInfo, HofIndex},
        },
        model::ids::QueID,
    };

    #[test]
    fn view_projects_progress_and_skip_flags() {
        let que = WorkerQue {
            que_id: QueID::new(),
            todo_pages: vec![1],
            todo_accounts: vec!["a".into(), "b".into()],
            invalid_pages: vec![],
            invalid_accounts: vec!["123".into()],
            in_flight_pages: vec![],
            in_flight_accounts: ["c".to_string()].into_iter().collect(),
            order: CrawlingOrder::TopDown,
            lvl_skipped_accounts: BTreeMap::from([(5, vec!["low".into()])]),
            guild_skipped_accounts: BTreeMap::from([(
                50,
                vec!["noguild".into()],
            )]),
            only_in_guild: true,
            min_level: 10,
            max_level: 200,
            self_init: false,
        };
        let mut hof = HofIndex::default();
        hof.player_info.insert(
            1,
            CharacterInfo {
                equipment: vec![],
                name: "crawled".into(),
                uid: 1,
                level: 150,
                stats: None,
                fetch_date: None,
                class: None,
                fighter: None,
            },
        );
        let job = CrawlJobState::new(que, hof);
        let view = CrawlView::from_job(&job);

        assert_eq!(view.remaining, 51 + 2 + 1);
        assert_eq!(view.crawled, 1);
        assert_eq!(view.order, CrawlingOrder::TopDown);
        assert_eq!(view.min_level, 10);
        assert_eq!(view.max_level, 200);
        assert!(view.only_in_guild);
        assert!(view.has_lvl_skipped);
        assert!(view.has_guild_skipped);
        assert_eq!(view.invalid_accounts, vec!["123".to_string()]);
        assert_eq!(view.last_update, job.last_update);
    }
}
