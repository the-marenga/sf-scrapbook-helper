use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sf_api::gamestate::{
    character::Class, items::EquipmentSlot, unlockables::EquipmentIdent,
};

use super::{
    backup::ZHofBackup, crawl_queue::CrawlingOrder, hof::CharacterInfo,
};

const MAGIC: &[u8; 6] = b"ZHOF3\0";
const VERSION: u8 = 1;
pub const DEFAULT_LEVEL: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct EquipKey {
    model_id: u16,
    color: u8,
    slot: u8,
    class: u8,
}

#[derive(Serialize, Deserialize)]
struct WireEquip {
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
    lvl_skipped_accounts: Vec<(u32, Vec<String>)>,
    guild_skipped_accounts: Vec<(u32, Vec<String>)>,
    uids_delta: Vec<u32>,
    levels: Vec<u16>,
    names: Vec<String>,
    equipment_dict: Vec<WireEquip>,
    equipment_counts: Vec<u8>,
    equipment_deltas: Vec<u32>,
}

fn slot_code(slot: EquipmentSlot) -> u8 {
    match slot {
        EquipmentSlot::Hat => 1,
        EquipmentSlot::BreastPlate => 2,
        EquipmentSlot::Gloves => 3,
        EquipmentSlot::FootWear => 4,
        EquipmentSlot::Amulet => 5,
        EquipmentSlot::Belt => 6,
        EquipmentSlot::Ring => 7,
        EquipmentSlot::Talisman => 8,
        EquipmentSlot::Weapon => 9,
        EquipmentSlot::Shield => 10,
    }
}

fn slot_from_code(code: u8) -> Result<EquipmentSlot> {
    Ok(match code {
        1 => EquipmentSlot::Hat,
        2 => EquipmentSlot::BreastPlate,
        3 => EquipmentSlot::Gloves,
        4 => EquipmentSlot::FootWear,
        5 => EquipmentSlot::Amulet,
        6 => EquipmentSlot::Belt,
        7 => EquipmentSlot::Ring,
        8 => EquipmentSlot::Talisman,
        9 => EquipmentSlot::Weapon,
        10 => EquipmentSlot::Shield,
        _ => bail!("unknown equipment slot code {code}"),
    })
}

fn class_code(class: Option<Class>) -> u8 {
    match class {
        None => 0,
        Some(Class::Warrior) => 1,
        Some(Class::Mage) => 2,
        Some(Class::Scout) => 3,
        Some(Class::Assassin) => 4,
        Some(Class::BattleMage) => 5,
        Some(Class::Berserker) => 6,
        Some(Class::DemonHunter) => 7,
        Some(Class::Druid) => 8,
        Some(Class::Bard) => 9,
        Some(Class::Necromancer) => 10,
        Some(Class::Paladin) => 11,
        Some(Class::PlagueDoctor) => 12,
        Some(Class::BloodWeaver) => 13,
    }
}

fn class_from_code(code: u8) -> Result<Option<Class>> {
    Ok(match code {
        0 => None,
        1 => Some(Class::Warrior),
        2 => Some(Class::Mage),
        3 => Some(Class::Scout),
        4 => Some(Class::Assassin),
        5 => Some(Class::BattleMage),
        6 => Some(Class::Berserker),
        7 => Some(Class::DemonHunter),
        8 => Some(Class::Druid),
        9 => Some(Class::Bard),
        10 => Some(Class::Necromancer),
        11 => Some(Class::Paladin),
        12 => Some(Class::PlagueDoctor),
        13 => Some(Class::BloodWeaver),
        _ => bail!("unknown class code {code}"),
    })
}

fn equip_key(ident: &EquipmentIdent) -> EquipKey {
    EquipKey {
        model_id: ident.model_id,
        color: ident.color,
        slot: slot_code(ident.typ),
        class: class_code(ident.class),
    }
}

fn order_code(order: CrawlingOrder) -> u8 {
    match order {
        CrawlingOrder::Random => 0,
        CrawlingOrder::TopDown => 1,
        CrawlingOrder::BottomUp => 2,
    }
}

fn order_from_code(code: u8) -> Result<CrawlingOrder> {
    Ok(match code {
        0 => CrawlingOrder::Random,
        1 => CrawlingOrder::TopDown,
        2 => CrawlingOrder::BottomUp,
        _ => bail!("unknown crawling order code {code}"),
    })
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
    let equipment_dict = dict
        .iter()
        .map(|key| WireEquip {
            model_id: key.model_id,
            color: key.color,
            slot: key.slot,
            class: key.class,
        })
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
        for (idx, &id) in ids.iter().enumerate() {
            let delta = if idx == 0 { id } else { id - prev };
            equipment_deltas.push(delta);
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
        todo_pages: backup
            .todo_pages
            .iter()
            .map(|page| u32::try_from(*page).context("todo page out of range"))
            .collect::<Result<_>>()?,
        invalid_pages: backup
            .invalid_pages
            .iter()
            .map(|page| {
                u32::try_from(*page).context("invalid page out of range")
            })
            .collect::<Result<_>>()?,
        todo_accounts: backup.todo_accounts.clone(),
        invalid_accounts: backup.invalid_accounts.clone(),
        lvl_skipped_accounts: backup
            .lvl_skipped_accounts
            .iter()
            .map(|(level, names)| (*level, names.clone()))
            .collect(),
        guild_skipped_accounts: backup
            .guild_skipped_accounts
            .iter()
            .map(|(level, names)| (*level, names.clone()))
            .collect(),
        uids_delta,
        levels,
        names,
        equipment_dict,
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
    for i in 0..char_count {
        let count = usize::from(wire.equipment_counts[i]);
        let mut equipment = Vec::with_capacity(count);
        let mut prev = 0u32;
        for idx in 0..count {
            let delta = *wire
                .equipment_deltas
                .get(cursor)
                .context("equipment deltas truncated")?;
            cursor += 1;
            let id = if idx == 0 {
                delta
            } else {
                prev.checked_add(delta)
                    .context("equipment index overflow")?
            };
            prev = id;
            let ident = dict.get(id as usize).with_context(|| {
                format!("equipment index {id} out of range")
            })?;
            equipment.push(*ident);
        }
        characters.push(CharacterInfo {
            equipment,
            name: wire.names[i].clone(),
            uid: uids[i],
            level: wire.levels[i],
            stats: None,
            fetch_date: None,
            class: None,
            fighter: None,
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
        export_time: match wire.export_time {
            Some((secs, nanos)) => Some(
                DateTime::<Utc>::from_timestamp(secs, nanos)
                    .context("invalid export_time timestamp")?,
            ),
            None => None,
        },
        characters,
        lvl_skipped_accounts: wire.lvl_skipped_accounts.into_iter().collect(),
        guild_skipped_accounts: wire
            .guild_skipped_accounts
            .into_iter()
            .collect(),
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
    use super::*;
    use sf_api::gamestate::items::EquipmentSlot;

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
                    stats: None,
                    fetch_date: None,
                    class: None,
                    fighter: None,
                },
                CharacterInfo {
                    equipment: vec![item(1, EquipmentSlot::Hat)],
                    name: "Bob".to_string(),
                    uid: 5,
                    level: 50,
                    stats: None,
                    fetch_date: None,
                    class: None,
                    fighter: None,
                },
            ],
            lvl_skipped_accounts: Default::default(),
            guild_skipped_accounts: Default::default(),
            only_in_guild: false,
            min_level: 0,
            max_level: 9999,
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
    fn rejects_non_zhof3_data() {
        assert!(decode(b"not a zhof file").is_err());
        assert!(decode(&[]).is_err());
    }
}
