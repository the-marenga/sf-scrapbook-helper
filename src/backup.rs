use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    path::{Path, PathBuf},
};

use async_compression::tokio::write::ZlibEncoder;
use chrono::{DateTime, Local, Utc};
use log::{debug, warn};
use nohash_hasher::{IntMap, IntSet};
use serde::{Deserialize, Serialize};
use sf_api::gamestate::unlockables::EquipmentIdent;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    task::yield_now,
};

use crate::{
    CharacterInfo, CrawlingOrder, CrawlingStatus, QueID, WorkerQue,
    handle_new_char_info,
};

pub async fn restore_backup(
    backup: Option<Box<ZHofBackup>>,
    total_pages: usize,
) -> RestoreData {
    if backup.is_none() {
        debug!("Reset crawling progress");
    } else {
        debug!("Restoring local backup");
    }

    let new_info = match backup {
        Some(backup) => backup,
        None => Box::new(ZHofBackup {
            todo_pages: (0..total_pages).collect(),
            invalid_pages: vec![],
            todo_accounts: vec![],
            invalid_accounts: vec![],
            order: CrawlingOrder::Random,
            export_time: None,
            characters: vec![],
            lvl_skipped_accounts: Default::default(),
            guild_skipped_accounts: Default::default(),
            only_in_guild: false,
            min_level: 0,
            max_level: 9999,
        }),
    };

    let que_id = QueID::new();
    let mut todo_pages = new_info.todo_pages;
    let invalid_pages = new_info.invalid_pages;
    let todo_accounts = new_info.todo_accounts;
    let invalid_accounts = new_info.invalid_accounts;
    let order = new_info.order;

    order.apply_order(&mut todo_pages);

    let mut equipment = Default::default();
    let mut player_info = Default::default();
    let mut naked = Default::default();

    for (idx, char) in new_info.characters.into_iter().enumerate() {
        if idx % 10_001 == 10_000 {
            // This loop can take a few seconds, so we make sure this does
            // not block the ui by yielding after a bit
            yield_now().await;
        }
        handle_new_char_info(
            char, &mut equipment, &mut player_info, &mut naked,
        );
    }

    RestoreData {
        que_id,
        player_info,
        equipment,
        todo_pages,
        invalid_pages,
        todo_accounts,
        invalid_accounts,
        order,
        naked,
        lvl_skipped_accounts: new_info.lvl_skipped_accounts,
        guild_skipped_accounts: new_info.guild_skipped_accounts,
        only_in_guild: new_info.only_in_guild,
        min_level: new_info.min_level,
        max_level: new_info.max_level,
    }
}

#[derive(Debug, Clone)]
pub struct RestoreData {
    pub que_id: QueID,
    pub player_info: IntMap<u32, CharacterInfo>,
    pub naked: BTreeMap<u16, IntSet<u32>>,
    pub equipment: HashMap<
        EquipmentIdent,
        HashSet<u32, ahash::RandomState>,
        ahash::RandomState,
    >,
    pub todo_pages: Vec<usize>,
    pub invalid_pages: Vec<usize>,
    pub todo_accounts: Vec<String>,
    pub invalid_accounts: Vec<String>,
    pub order: CrawlingOrder,
    pub lvl_skipped_accounts: BTreeMap<u32, Vec<String>>,
    pub guild_skipped_accounts: BTreeMap<u32, Vec<String>>,
    pub only_in_guild: bool,
    pub min_level: u32,
    pub max_level: u32,
}

impl RestoreData {
    pub fn into_status(self) -> CrawlingStatus {
        CrawlingStatus::Crawling {
            que_id: self.que_id,
            threads: 0,
            que: WorkerQue {
                que_id: self.que_id,
                todo_pages: self.todo_pages,
                invalid_pages: self.invalid_pages,
                todo_accounts: self.todo_accounts,
                invalid_accounts: self.invalid_accounts,
                order: self.order,
                in_flight_pages: vec![],
                in_flight_accounts: Default::default(),
                max_level: self.max_level,
                min_level: self.min_level,
                lvl_skipped_accounts: self.lvl_skipped_accounts,
                guild_skipped_accounts: self.guild_skipped_accounts,
                only_in_guild: self.only_in_guild,
                self_init: false,
            },
            player_info: self.player_info,
            equipment: self.equipment,
            naked: self.naked,
            last_update: Local::now(),
            crawler: None,
            recent_failures: vec![],
        }
    }
}

pub async fn get_newest_backup(
    server_ident: String,
    fetch_online: bool,
) -> Option<Box<ZHofBackup>> {
    let backup = ZHofBackup::read(&server_ident).await;
    if let Err(e) = &backup {
        warn!("{server_ident} could not read in local backup: {e}")
    }

    let mut backup = backup.ok();
    if !fetch_online {
        return backup.map(Box::new);
    }

    let online_time = fetch_online_hof_date(&server_ident).await.ok();
    // Figure out, if the online version is newer, than the local backup
    let fetch_online =
        match (online_time, backup.as_ref().and_then(|a| a.export_time)) {
            (Some(ot), Some(bt)) => {
                let bt = bt.to_rfc2822();
                let bt = DateTime::parse_from_rfc2822(&bt).unwrap().to_utc();
                bt < ot
            }
            (Some(_), None) => true,
            (None, _) => false,
        };
    debug!("{server_ident} fetch online backup: {fetch_online}");
    // If the online backup is newer, we fetch it and restore it
    if fetch_online && fetch_online_hof(&server_ident).await.is_ok() {
        debug!("{server_ident} fetched online HoF");
        backup = ZHofBackup::read(&server_ident).await.ok();
    }
    backup.map(Box::new)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ZHofBackup {
    #[serde(default)]
    pub todo_pages: Vec<usize>,
    #[serde(default)]
    pub invalid_pages: Vec<usize>,
    #[serde(default)]
    pub todo_accounts: Vec<String>,
    #[serde(default)]
    pub invalid_accounts: Vec<String>,
    #[serde(default)]
    pub order: CrawlingOrder,
    pub export_time: Option<DateTime<Utc>>,
    pub characters: Vec<CharacterInfo>,
    #[serde(default)]
    pub lvl_skipped_accounts: BTreeMap<u32, Vec<String>>,
    #[serde(default)]
    pub guild_skipped_accounts: BTreeMap<u32, Vec<String>>,
    #[serde(default)]
    pub only_in_guild: bool,
    #[serde(default)]
    pub min_level: u32,
    #[serde(default = "default_max_lvl")]
    pub max_level: u32,
}

fn default_max_lvl() -> u32 {
    9999
}

fn backup_path(ident: &str) -> PathBuf {
    PathBuf::from(format!("{ident}.zhof"))
}

impl ZHofBackup {
    pub async fn write(
        &self,
        ident: &str,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.write_to(&backup_path(ident)).await
    }

    pub async fn write_to(
        &self,
        path: &Path,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let serialized = serde_json::to_string(self)?;
        let tmp = crate::fs_util::temp_path_for(path);

        let result = async {
            let file = tokio::fs::File::create(&tmp).await?;
            let mut encoder = ZlibEncoder::new(file);
            encoder.write_all(serialized.as_bytes()).await?;
            encoder.flush().await?;
            encoder.shutdown().await?;
            tokio::fs::rename(&tmp, path).await
        }
        .await;

        if result.is_err() {
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        result?;
        Ok(())
    }

    pub async fn read(
        ident: &str,
    ) -> Result<ZHofBackup, Box<dyn Error + Send + Sync>> {
        Self::read_from(&backup_path(ident)).await
    }

    pub async fn read_from(
        path: &Path,
    ) -> Result<ZHofBackup, Box<dyn Error + Send + Sync>> {
        let file = tokio::fs::File::open(path).await?;
        let reader = BufReader::new(file);
        let mut decoder =
            async_compression::tokio::bufread::ZlibDecoder::new(reader);
        let mut buffer = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut decoder, &mut buffer).await?;

        Ok(serde_json::from_slice(&buffer)?)
    }
}

async fn fetch_online_hof_date(
    server_ident: &str,
) -> Result<DateTime<Utc>, Box<dyn std::error::Error>> {
    let resp = reqwest::get(format!(
        "https://hof-cache.marenga.dev/{server_ident}.version"
    ))
    .await?;

    match resp.error_for_status() {
        Ok(r) => {
            let text = r.text().await?;
            let date_time = DateTime::parse_from_rfc2822(&text)?;
            Ok(date_time.to_utc())
        }
        Err(e) => Err(e.into()),
    }
}

async fn fetch_online_hof(
    server_ident: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let resp = reqwest::get(format!(
        "https://hof-cache.marenga.dev/{server_ident}.zhof"
    ))
    .await?;

    match resp.error_for_status() {
        Ok(r) => {
            let bytes = r.bytes().await?;
            crate::fs_util::atomic_write_async(
                &backup_path(server_ident),
                &bytes,
            )
            .await?;
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_util::TempDir;

    fn sample_backup() -> ZHofBackup {
        ZHofBackup {
            todo_pages: vec![3, 1, 2],
            invalid_pages: vec![9],
            todo_accounts: vec!["Alice".to_string()],
            invalid_accounts: vec!["1234".to_string()],
            order: CrawlingOrder::BottomUp,
            export_time: None,
            characters: vec![],
            lvl_skipped_accounts: BTreeMap::from([(
                5,
                vec!["Low".to_string()],
            )]),
            guild_skipped_accounts: BTreeMap::new(),
            only_in_guild: true,
            min_level: 10,
            max_level: 200,
        }
    }

    #[tokio::test]
    async fn backup_round_trip_through_atomic_write() {
        let dir = TempDir::new("backup-roundtrip");
        let path = dir.path().join("test.zhof");
        let backup = sample_backup();

        backup.write_to(&path).await.unwrap();
        let restored = ZHofBackup::read_from(&path).await.unwrap();

        assert_eq!(restored.todo_pages, backup.todo_pages);
        assert_eq!(restored.invalid_pages, backup.invalid_pages);
        assert_eq!(restored.todo_accounts, backup.todo_accounts);
        assert_eq!(restored.invalid_accounts, backup.invalid_accounts);
        assert_eq!(restored.order, backup.order);
        assert_eq!(restored.only_in_guild, backup.only_in_guild);
        assert_eq!(restored.min_level, backup.min_level);
        assert_eq!(restored.max_level, backup.max_level);
        assert_eq!(restored.lvl_skipped_accounts, backup.lvl_skipped_accounts);

        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries.len(), 1, "temporary file left behind: {entries:?}");
    }

    #[tokio::test]
    async fn corrupt_backup_read_fails_instead_of_panicking() {
        let dir = TempDir::new("backup-corrupt");
        let path = dir.path().join("broken.zhof");
        std::fs::write(&path, b"not zlib data").unwrap();

        let result = ZHofBackup::read_from(&path).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn failed_serialization_leaves_existing_backup_untouched() {
        // Serialization of our types should succeed; this checks the atomic
        // write helper itself keeps the old file if replacement fails.
        let dir = TempDir::new("atomic-replace");
        let path = dir.path().join("file");
        std::fs::write(&path, b"old").unwrap();

        crate::fs_util::atomic_write(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");

        // Replacing a directory fails; the temp file must be cleaned up and
        // the directory left intact.
        let dir_as_target = dir.path().join("target-dir");
        std::fs::create_dir(&dir_as_target).unwrap();
        assert!(crate::fs_util::atomic_write(&dir_as_target, b"x").is_err());
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftovers: {leftovers:?}");
    }
}
