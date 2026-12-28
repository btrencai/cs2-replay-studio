use crate::{codec::Player, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

#[derive(Deserialize)]
struct Skin {
    id: u16,
    min: f64,
    max: f64,
    body: i32,
    model: Option<u16>,
}
#[derive(Deserialize)]
struct Weapon {
    id: u16,
    name: String,
    skins: Vec<Skin>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Sticker {
    slot: u8,
    id: u32,
    wear: f64,
    rotation: f64,
}
#[derive(Serialize, Deserialize, Clone)]
struct Pick {
    id: u16,
    kit: u16,
    seed: i32,
    wear: f64,
    keep: bool,
    stickers: Option<Vec<Sticker>>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Team {
    knife: u16,
    picks: BTreeMap<u16, Pick>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Plan {
    version: u8,
    teams: BTreeMap<u8, Team>,
}

static GEAR: LazyLock<Vec<Weapon>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../assets/catalog.json")).unwrap());
static MODELS: LazyLock<BTreeMap<u16, (u32, u64)>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../assets/models.json")).unwrap());
static STICKER_IDS: LazyLock<HashSet<u32>> = LazyLock::new(|| {
    let rows: Vec<(u32, &str, &str, &str)> =
        serde_json::from_str(include_str!("../../assets/stickers.json")).unwrap();
    rows.into_iter().map(|r| r.0).collect()
});
pub fn knife(id: u16) -> bool {
    (500..530).contains(&id)
}
impl Plan {
    pub fn prepare(&self, player: &Player) -> Result<Vec<replay_core::Edit>> {
        if self.version != 3 || self.teams.len() != 2 {
            return Err("请选择包含双方装备的配置。".into());
        }
        let mut edits = vec![];
        for side in [2, 3] {
            let team = self.teams.get(&side).ok_or("配置缺少阵营")?;
            if !knife(team.knife) || !MODELS.contains_key(&team.knife) {
                return Err("刀型不可用".into());
            }
            let owned = player.own.get(&side).map_or(&[][..], Vec::as_slice);
            for (&id, p) in &team.picks {
                let gun = GEAR
                    .iter()
                    .find(|g| g.id == id && p.id == id)
                    .ok_or("装备编号不匹配")?;
                if p.keep || (knife(id) && id != team.knife) {
                    continue;
                }
                let Some(s) = gun.skins.iter().find(|s| s.id == p.kit) else {
                    return Err(format!("{} 的涂装不匹配", gun.name));
                };
                if !(s.min..=s.max).contains(&p.wear) || !(0..=1000).contains(&p.seed) {
                    return Err(format!("{} 的磨损或模板越界", gun.name));
                }
                if let Some(list) = p.stickers.as_ref().filter(|_| !knife(id)) {
                    let mut seen = HashSet::new();
                    if list.len() > 5
                        || list.iter().any(|x| {
                            !seen.insert(x.slot)
                                || x.slot >= 5
                                || !STICKER_IDS.contains(&x.id)
                                || !(0.0..=1.0).contains(&x.wear)
                                || !(-180.0..=180.0).contains(&x.rotation)
                        })
                    {
                        return Err(format!("请检查 {} 的印花编号、槽位与磨损", gun.name));
                    }
                }
                let item = if knife(id) { 42 } else { id };
                let mut model = s.model.unwrap_or(0);
                let (subclass, resource) = if knife(id) {
                    if !owned.iter().any(|&x| MODELS.contains_key(&x)) {
                        continue;
                    }
                    model = id;
                    MODELS[&id]
                } else {
                    if !owned.contains(&id) {
                        continue;
                    }
                    (0, 0)
                };
                edits.push(replay_core::Edit {
                    team: side,
                    item,
                    selection: replay_core::Selection {
                        kit: p.kit as i32,
                        seed: p.seed,
                        wear: p.wear as f32,
                        body: s.body,
                        model: model as i32,
                        resource,
                        subclass,
                        stickers: if knife(id) {
                            replay_core::StickerPolicy::Keep
                        } else {
                            match &p.stickers {
                                None => replay_core::StickerPolicy::Keep,
                                Some(list) if list.is_empty() => replay_core::StickerPolicy::Clear,
                                Some(list) => replay_core::StickerPolicy::Replace(
                                    list.iter()
                                        .map(|x| replay_core::Sticker {
                                            slot: x.slot,
                                            id: x.id,
                                            wear: x.wear as f32,
                                            rotation: x.rotation as f32,
                                        })
                                        .collect(),
                                ),
                            }
                        },
                    },
                });
            }
        }
        if edits.is_empty() {
            return Err(
                "所选玩家没有符合条件的自有装备。可以切换阵营或取消「保留原皮肤」。".into(),
            );
        }
        Ok(edits)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_ids() {
        assert_eq!(MODELS[&515], (4104966097, 13478092056631755737));
        assert_eq!(MODELS[&507], (4264343173, 1494623824775979189));
        assert_eq!(MODELS[&508], (2641792707, 13525979948781164116));
        assert_eq!(MODELS[&525], (1149610255, 7206500335704109463));
        assert!(STICKER_IDS.contains(&4963));
        assert_eq!(GEAR.len(), 56);
    }
}
