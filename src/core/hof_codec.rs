use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sf_api::gamestate::character::Class;
use sf_api::gamestate::items::EquipmentSlot;
use sf_api::gamestate::unlockables::EquipmentIdent;

use crate::core::crawl_queue::CrawlingOrder;
use crate::core::hof::CharacterInfo;
use crate::persist::backup::ZHofBackup;

const MAGIC: &[u8; 6] = b"ZHOF3\0";
const VERSION: u8 = 1;
pub const DEFAULT_LEVEL: i32 = 3;

macro_rules! codec {
    ($code:ident, $from:ident, $ty:ty, $what:literal; $($c:literal => $v:expr),+ $(,)?) => {
        fn $code(value: $ty) -> u8 {
            const TABLE: &[($ty, u8)] = &[$(($v, $c)),+];
            TABLE.iter().find(|&&(entry, _)| entry == value)
                .expect("codec table covers every value").1
        }
        fn $from(code: u8) -> Result<$ty> {
            const TABLE: &[($ty, u8)] = &[$(($v, $c)),+];
            TABLE.iter().find(|&&(_, entry)| entry == code)
                .map(|&(value, _)| value)
                .with_context(|| format!("unknown {} code {code}", $what))
        }
    };
}

codec! {
    slot_code, slot_from_code, EquipmentSlot, "equipment slot";
    1 => EquipmentSlot::Hat, 2 => EquipmentSlot::BreastPlate,
    3 => EquipmentSlot::Gloves, 4 => EquipmentSlot::FootWear,
    5 => EquipmentSlot::Amulet, 6 => EquipmentSlot::Belt,
    7 => EquipmentSlot::Ring, 8 => EquipmentSlot::Talisman,
    9 => EquipmentSlot::Weapon, 10 => EquipmentSlot::Shield
}

codec! {
    class_code, class_from_code, Option<Class>, "class";
    0 => None, 1 => Some(Class::Warrior), 2 => Some(Class::Mage),
    3 => Some(Class::Scout), 4 => Some(Class::Assassin),
    5 => Some(Class::BattleMage), 6 => Some(Class::Berserker),
    7 => Some(Class::DemonHunter), 8 => Some(Class::Druid),
    9 => Some(Class::Bard), 10 => Some(Class::Necromancer),
    11 => Some(Class::Paladin), 12 => Some(Class::PlagueDoctor),
    13 => Some(Class::BloodWeaver)
}

codec! {
    order_code, order_from_code, CrawlingOrder, "crawling order";
    0 => CrawlingOrder::Random, 1 => CrawlingOrder::TopDown,
    2 => CrawlingOrder::BottomUp
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
)]
struct EquipKey {
    model_id: u16,
    color: u8,
    slot: u8,
    class: u8,
}

#[derive(Serialize, Deserialize)]
struct ColumnarZhof {
    export_time: Option<(i64, u32)>,
    order: u8,
    only_in_guild: bool,
    min_level: u32,
    max_level: u32,
    todo_pages: Vec<u32>,
    invalid_pages: Vec<u32>,
    todo_accounts: Vec<String>,
    invalid_accounts: Vec<String>,
    lvl_skipped_accounts: BTreeMap<u32, Vec<String>>,
    guild_skipped_accounts: BTreeMap<u32, Vec<String>>,
    uids_delta: Vec<u32>,
    levels: Vec<u16>,
    names: Vec<String>,
    equipment_dict: Vec<EquipKey>,
    equipment_counts: Vec<u8>,
    equipment_deltas: Vec<u32>,
}

fn equip_key(ident: &EquipmentIdent) -> EquipKey {
    EquipKey {
        model_id: ident.model_id,
        color: ident.color,
        slot: slot_code(ident.typ),
        class: class_code(ident.class),
    }
}

fn page_codes(pages: &[usize], kind: &str) -> Result<Vec<u32>> {
    pages
        .iter()
        .map(|&page| u32::try_from(page))
        .collect::<Result<Vec<_>, _>>()
        .with_context(|| format!("{kind} page out of range"))
}

fn to_columnar(backup: &ZHofBackup) -> Result<ColumnarZhof> {
    let mut chars: Vec<&CharacterInfo> = backup.characters.iter().collect();
    chars.sort_by_key(|character| character.uid);

    let mut keys: BTreeSet<EquipKey> = BTreeSet::new();
    for character in &chars {
        for equipment in &character.equipment {
            keys.insert(equip_key(equipment));
        }
    }
    let dict: Vec<EquipKey> = keys.into_iter().collect();
    let index: HashMap<EquipKey, u32> = dict
        .iter()
        .enumerate()
        .map(|(idx, key)| (*key, idx as u32))
        .collect();

    let mut uids_delta = Vec::with_capacity(chars.len());
    let mut prev_uid = 0u32;
    for character in &chars {
        uids_delta.push(character.uid - prev_uid);
        prev_uid = character.uid;
    }

    let levels = chars.iter().map(|character| character.level).collect();
    let names = chars
        .iter()
        .map(|character| character.name.clone())
        .collect();

    let mut equipment_counts = Vec::with_capacity(chars.len());
    let mut equipment_deltas = Vec::new();
    for character in &chars {
        let mut ids: Vec<u32> = character
            .equipment
            .iter()
            .map(|equipment| index[&equip_key(equipment)])
            .collect();
        ids.sort_unstable();
        equipment_counts
            .push(u8::try_from(ids.len()).context("too much equipment")?);
        let mut prev = 0u32;
        for &id in &ids {
            equipment_deltas.push(id - prev);
            prev = id;
        }
    }

    Ok(ColumnarZhof {
        export_time: backup
            .export_time
            .map(|time| (time.timestamp(), time.timestamp_subsec_nanos())),
        order: order_code(backup.order),
        only_in_guild: backup.only_in_guild,
        min_level: backup.min_level,
        max_level: backup.max_level,
        todo_pages: page_codes(&backup.todo_pages, "todo")?,
        invalid_pages: page_codes(&backup.invalid_pages, "invalid")?,
        todo_accounts: backup.todo_accounts.clone(),
        invalid_accounts: backup.invalid_accounts.clone(),
        lvl_skipped_accounts: backup.lvl_skipped_accounts.clone(),
        guild_skipped_accounts: backup.guild_skipped_accounts.clone(),
        uids_delta,
        levels,
        names,
        equipment_dict: dict,
        equipment_counts,
        equipment_deltas,
    })
}

fn from_columnar(wire: ColumnarZhof) -> Result<ZHofBackup> {
    let char_count = wire.names.len();
    if wire.uids_delta.len() != char_count
        || wire.levels.len() != char_count
        || wire.equipment_counts.len() != char_count
    {
        bail!("columnar column length mismatch");
    }

    let mut dict = Vec::with_capacity(wire.equipment_dict.len());
    for entry in wire.equipment_dict {
        dict.push(EquipmentIdent {
            class: class_from_code(entry.class)?,
            typ: slot_from_code(entry.slot)?,
            model_id: entry.model_id,
            color: entry.color,
        });
    }

    let mut uids = Vec::with_capacity(char_count);
    let mut prev_uid = 0u32;
    for delta in wire.uids_delta {
        prev_uid = prev_uid.checked_add(delta).context("uid overflow")?;
        uids.push(prev_uid);
    }

    let mut characters = Vec::with_capacity(char_count);
    let mut cursor = 0usize;
    for (i, name) in wire.names.into_iter().enumerate() {
        let count = usize::from(wire.equipment_counts[i]);
        let mut equipment = Vec::with_capacity(count);
        let mut prev = 0u32;
        for _ in 0..count {
            let delta = *wire
                .equipment_deltas
                .get(cursor)
                .context("equipment deltas truncated")?;
            cursor += 1;
            prev = prev
                .checked_add(delta)
                .context("equipment index overflow")?;
            let ident = dict.get(prev as usize).with_context(|| {
                format!("equipment index {prev} out of range")
            })?;
            equipment.push(*ident);
        }
        characters.push(CharacterInfo {
            equipment,
            name,
            uid: uids[i],
            level: wire.levels[i],
            ..Default::default()
        });
    }
    if cursor != wire.equipment_deltas.len() {
        bail!("trailing equipment deltas");
    }

    Ok(ZHofBackup {
        todo_pages: wire.todo_pages.into_iter().map(|p| p as usize).collect(),
        invalid_pages: wire
            .invalid_pages
            .into_iter()
            .map(|p| p as usize)
            .collect(),
        todo_accounts: wire.todo_accounts,
        invalid_accounts: wire.invalid_accounts,
        order: order_from_code(wire.order)?,
        export_time: wire
            .export_time
            .map(|(secs, nanos)| {
                DateTime::<Utc>::from_timestamp(secs, nanos)
                    .context("invalid export_time timestamp")
            })
            .transpose()?,
        characters,
        lvl_skipped_accounts: wire.lvl_skipped_accounts,
        guild_skipped_accounts: wire.guild_skipped_accounts,
        only_in_guild: wire.only_in_guild,
        min_level: wire.min_level,
        max_level: wire.max_level,
    })
}

pub fn encode(backup: &ZHofBackup) -> Result<Vec<u8>> {
    encode_with_level(backup, DEFAULT_LEVEL)
}

pub fn encode_with_level(backup: &ZHofBackup, level: i32) -> Result<Vec<u8>> {
    let columnar = to_columnar(backup)?;
    let raw =
        postcard::to_allocvec(&columnar).context("postcard encode failed")?;
    let compressed = zstd::stream::encode_all(raw.as_slice(), level)
        .context("zstd compression failed")?;
    let mut out = Vec::with_capacity(MAGIC.len() + 1 + compressed.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&compressed);
    Ok(out)
}

pub fn decode(data: &[u8]) -> Result<ZHofBackup> {
    if data.len() < MAGIC.len() + 1 || &data[..MAGIC.len()] != MAGIC {
        bail!("bad zhof3 magic");
    }
    let version = data[MAGIC.len()];
    if version != VERSION {
        bail!("unsupported zhof3 version {version}");
    }
    let raw = zstd::stream::decode_all(&data[MAGIC.len() + 1..])
        .context("zstd decompression failed")?;
    let columnar: ColumnarZhof =
        postcard::from_bytes(&raw).context("postcard decode failed")?;
    from_columnar(columnar)
}

#[cfg(test)]
mod tests {
    use sf_api::gamestate::items::EquipmentSlot;

    use super::*;

    fn item(model_id: u16, slot: EquipmentSlot) -> EquipmentIdent {
        EquipmentIdent {
            class: Some(Class::Warrior),
            typ: slot,
            model_id,
            color: 2,
        }
    }

    fn sample_backup() -> ZHofBackup {
        ZHofBackup {
            todo_pages: vec![1, 2],
            invalid_pages: vec![3],
            todo_accounts: vec!["Bob".to_string()],
            invalid_accounts: vec!["123".to_string()],
            order: CrawlingOrder::TopDown,
            export_time: Some(Utc::now()),
            characters: vec![
                CharacterInfo {
                    equipment: vec![
                        item(1, EquipmentSlot::Hat),
                        item(2, EquipmentSlot::Weapon),
                    ],
                    name: "Alice".to_string(),
                    uid: 10,
                    level: 100,
                    ..Default::default()
                },
                CharacterInfo {
                    equipment: vec![item(1, EquipmentSlot::Hat)],
                    name: "Bob".to_string(),
                    uid: 5,
                    level: 50,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn round_trips_backup() {
        let backup = sample_backup();
        let bytes = encode(&backup).unwrap();
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.export_time, backup.export_time);
        assert_eq!(decoded.order, CrawlingOrder::TopDown);
        assert_eq!(decoded.todo_pages, vec![1, 2]);
        assert_eq!(decoded.invalid_pages, vec![3]);
        assert_eq!(decoded.todo_accounts, vec!["Bob"]);
        assert_eq!(decoded.invalid_accounts, vec!["123"]);
        assert_eq!(decoded.characters.len(), 2);
        assert_eq!(decoded.characters[0].name, "Bob");
        assert_eq!(decoded.characters[1].name, "Alice");
        assert_eq!(decoded.characters[1].equipment.len(), 2);
    }

    #[test]
    fn codec_round_trips_all_codes() {
        for code in 1..=10 {
            assert_eq!(slot_code(slot_from_code(code).unwrap()), code);
        }
        for code in 0..=13 {
            assert_eq!(class_code(class_from_code(code).unwrap()), code);
        }
        for code in 0..=2 {
            assert_eq!(order_code(order_from_code(code).unwrap()), code);
        }
        assert!(slot_from_code(0).is_err() && slot_from_code(11).is_err());
        assert!(class_from_code(14).is_err() && order_from_code(3).is_err());
    }

    #[test]
    fn rejects_non_zhof3_data() {
        assert!(decode(b"not a zhof file").is_err());
        assert!(decode(&[]).is_err());
    }
}
