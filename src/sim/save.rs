//! 存档：自定义二进制格式，读档时逐字段还原。
//!
//! 安全边界：
//! - 读档全程做边界与上限校验，不依赖 panic 兜底（`catch_unwind` 只作为最后一道防线）。
//! - 尾部带 CRC32；写入走「临时文件 + rename」，中途断电不会破坏上一份好存档。

use super::*;

/// 存档体积上限：正常一个世界 1–3 MB，超过 64 MB 一律视为损坏/恶意
const MAX_SAVE_BYTES: usize = 64 << 20;

/// CRC32（IEEE 802.3，反射多项式 0xEDB88320），用来发现存档被截断或改写
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, e) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *e = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// 先写同目录临时文件再 rename 覆盖：任何时刻磁盘上都有一份完整的存档
fn write_atomic(path: &str, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = format!("{path}.tmp");
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

impl World {
    pub fn save_to(&self, path: &str) -> std::io::Result<()> {
        let mut b: Vec<u8> = Vec::with_capacity(1 << 20);
        fn f32b(b: &mut Vec<u8>, v: f32) {
            b.extend_from_slice(&v.to_le_bytes());
        }
        fn strb(b: &mut Vec<u8>, s: &str) {
            let by = s.as_bytes();
            b.extend_from_slice(&(by.len() as u16).to_le_bytes());
            b.extend_from_slice(by);
        }
        b.extend_from_slice(b"PGX5");
        b.extend_from_slice(&self.seed.to_le_bytes());
        f32b(&mut b, self.age);
        f32b(&mut b, self.power);
        b.extend_from_slice(&(self.terrain.len() as u32).to_le_bytes());
        for t in &self.terrain {
            b.push(*t as u8);
        }
        b.extend_from_slice(&self.farm_owner);
        b.extend_from_slice(&self.fert);
        b.extend_from_slice(&self.rock_hp);
        b.extend_from_slice(&(self.units.len() as u32).to_le_bytes());
        for u in &self.units {
            b.extend_from_slice(&u.id.to_le_bytes());
            f32b(&mut b, u.x);
            f32b(&mut b, u.y);
            b.push(u.f);
            b.push(u.job as u8);
            b.push(match u.kind {
                UnitKind::Melee => 0,
                UnitKind::Ranged => 1,
                UnitKind::Heavy => 2,
            });
            b.push(u.level);
            f32b(&mut b, u.xp);
            f32b(&mut b, u.hp);
            f32b(&mut b, u.maxhp);
            f32b(&mut b, u.dir);
            f32b(&mut b, u.dir_t);
            f32b(&mut b, u.spd);
            b.push(u.idle as u8);
            f32b(&mut b, u.cool);
            f32b(&mut b, u.flash);
            f32b(&mut b, u.hit_t);
            b.push(u.act as u8);
            f32b(&mut b, u.act_t);
            f32b(&mut b, u.side);
            f32b(&mut b, u.stuck_t);
            f32b(&mut b, u.scout_tx);
            f32b(&mut b, u.scout_ty);
            b.push(u.hero as u8);
            b.extend_from_slice(&u.hero_name.to_le_bytes());
            b.extend_from_slice(&u.kills.to_le_bytes());
            b.push(u.dead as u8);
        }
        b.extend_from_slice(&(self.buildings.len() as u32).to_le_bytes());
        for x in &self.buildings {
            f32b(&mut b, x.x);
            f32b(&mut b, x.y);
            b.push(x.f);
            b.push(x.kind as u8);
            f32b(&mut b, x.hp);
            f32b(&mut b, x.build);
            f32b(&mut b, x.cool);
        }
        b.extend_from_slice(&(self.animals.len() as u32).to_le_bytes());
        for a in &self.animals {
            f32b(&mut b, a.x);
            f32b(&mut b, a.y);
            b.push(a.kind as u8);
            f32b(&mut b, a.hp);
            f32b(&mut b, a.dir);
            f32b(&mut b, a.dir_t);
            f32b(&mut b, a.flash);
            f32b(&mut b, a.hunger);
        }
        for fc in &self.factions {
            f32b(&mut b, fc.wood);
            f32b(&mut b, fc.food);
            f32b(&mut b, fc.stone);
            f32b(&mut b, fc.faith);
            for r in &fc.rel {
                f32b(&mut b, *r);
            }
            b.push(fc.mood as u8);
            f32b(&mut b, fc.cx);
            f32b(&mut b, fc.cy);
            b.extend_from_slice(&fc.kills.to_le_bytes());
        }
        for f in 0..3 {
            b.extend_from_slice(&(self.outposts[f].len() as u32).to_le_bytes());
            for o in &self.outposts[f] {
                f32b(&mut b, o.x);
                f32b(&mut b, o.y);
                f32b(&mut b, o.founded);
                strb(&mut b, &o.name);
            }
        }
        b.extend_from_slice(&(self.log.len() as u32).to_le_bytes());
        for e in &self.log {
            b.extend_from_slice(&e.year.to_le_bytes());
            b.push(e.tone);
            strb(&mut b, &e.text);
        }
        b.extend_from_slice(&(self.continents.len() as u32).to_le_bytes());
        for c in &self.continents {
            f32b(&mut b, c.x);
            f32b(&mut b, c.y);
            b.extend_from_slice(&(c.area as u32).to_le_bytes());
            strb(&mut b, &c.name);
        }
        b.extend_from_slice(&(self.history.len() as u32).to_le_bytes());
        for h in &self.history {
            for v in h {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        for f in 0..3 {
            b.extend_from_slice(&self.war_t[f].to_le_bytes());
            b.extend_from_slice(&self.wars[f].to_le_bytes());
            let t = self.war_target[f];
            b.push(t.is_some() as u8);
            if let Some((x, y)) = t {
                f32b(&mut b, x);
                f32b(&mut b, y);
            }
            b.extend_from_slice(&(self.known[f].len() as u32).to_le_bytes());
            for k in &self.known[f] {
                f32b(&mut b, k.0);
                f32b(&mut b, k.1);
                b.push(k.2);
            }
            b.extend_from_slice(&self.ambition[f].to_le_bytes());
        }
        b.extend_from_slice(&(self.goals.len() as u32).to_le_bytes());
        for g in &self.goals {
            b.extend_from_slice(&g.year.to_le_bytes());
            b.push(g.done as u8);
            strb(&mut b, &g.text);
        }
        b.extend_from_slice(&self.next_id.to_le_bytes());
        b.extend_from_slice(&self.goal_year.to_le_bytes());
        b.extend_from_slice(&self.wonder_owner.to_le_bytes());
        b.push(self.patron);
        b.extend_from_slice(&self.era);
        b.extend_from_slice(&self.doctrine);
        for f in 0..3 {
            b.extend_from_slice(&self.tech[f].to_le_bytes());
            f32b(&mut b, self.rp[f]);
        }
        for f in 0..3 {
            f32b(&mut b, self.war_exhaust[f]);
            for g in 0..3 {
                b.push(self.trade[f][g] as u8);
            }
        }
        // —— PGX5 之后的可选尾部（纯追加，旧存档没有也能读）——
        b.extend_from_slice(b"PGX5X");
        let mut tail: Vec<u8> = Vec::with_capacity(48);
        for f in 0..3 {
            for g in 0..3 {
                tail.push(self.alliance[f][g] as u8);
            }
        }
        tail.extend_from_slice(&self.fights.to_le_bytes());
        tail.extend_from_slice(&self.deaths.to_le_bytes());
        for f in 0..3 {
            tail.extend_from_slice(&self.peace_t[f].to_le_bytes());
        }
        b.extend_from_slice(&(tail.len() as u32).to_le_bytes());
        b.extend_from_slice(&tail);
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        write_atomic(path, &b)
    }

    /// 读档入口：损坏或旧版本的存档不会把游戏搞崩，直接返回 None
    pub fn load_from(path: &str) -> Option<World> {
        let data = std::fs::read(path).ok()?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| World::load_bytes(&data)))
            .ok()
            .flatten()
    }

    fn load_bytes(b: &[u8]) -> Option<World> {
        if b.len() < 8 || &b[0..4] != b"PGX5" || b.len() > MAX_SAVE_BYTES {
            return None;
        }
        let mut o = 4usize;
        // 所有读取宏都先做边界检查：越界直接判定存档损坏并返回 None，
        // 不再依赖索引 panic + catch_unwind 兜底（那样既慢又会在 stderr 刷噪声）。
        macro_rules! need {
            ($n:expr) => {{
                if o.checked_add($n)? > b.len() {
                    return None;
                }
            }};
        }
        macro_rules! u32b {
            () => {{
                need!(4);
                let v = u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                o += 4;
                v
            }};
        }
        macro_rules! u16b {
            () => {{
                need!(2);
                let v = u16::from_le_bytes([b[o], b[o + 1]]);
                o += 2;
                v
            }};
        }
        macro_rules! u64b {
            () => {{
                need!(8);
                let mut t = [0u8; 8];
                t.copy_from_slice(&b[o..o + 8]);
                o += 8;
                u64::from_le_bytes(t)
            }};
        }
        macro_rules! f32b {
            () => {{
                need!(4);
                let mut t = [0u8; 4];
                t.copy_from_slice(&b[o..o + 4]);
                o += 4;
                f32::from_le_bytes(t)
            }};
        }
        macro_rules! u8b {
            () => {{
                need!(1);
                let v = b[o];
                o += 1;
                v
            }};
        }
        macro_rules! strb {
            () => {{
                let n = u16b!() as usize;
                need!(n);
                let s = String::from_utf8_lossy(&b[o..o + n]).to_string();
                o += n;
                s
            }};
        }
        /// 长度字段统一走这里：上限不对就说明存档不是被截断就是被改过
        macro_rules! count {
            ($max:expr) => {{
                let v = u32b!() as usize;
                if v > $max {
                    return None;
                }
                v
            }};
        }

        let seed = u64b!();
        let age = f32b!();
        let power = f32b!();
        let n = u32b!() as usize;
        if n != W * H {
            return None;
        }
        let mut w = World::new(seed);
        w.terrain.clear();
        for _ in 0..n {
            let v = u8b!();
            // 旧版这里把 8（Terrain::Road）兜底成了 Ash，读档后全图道路变焦土。
            let t = match v {
                0 => Terrain::Water,
                1 => Terrain::Sand,
                2 => Terrain::Grass,
                3 => Terrain::Farm,
                4 => Terrain::Forest,
                5 => Terrain::Rock,
                6 => Terrain::Snow,
                7 => Terrain::Ash,
                8 => Terrain::Road,
                _ => return None,
            };
            w.terrain.push(t);
        }
        w.farm_owner.clear();
        for _ in 0..n {
            w.farm_owner.push(u8b!());
        }
        w.fert.clear();
        for _ in 0..n {
            w.fert.push(u8b!());
        }
        w.rock_hp.clear();
        for _ in 0..n {
            w.rock_hp.push(u8b!());
        }
        w.units.clear();
        let uc = count!(MAX_UNITS);
        for _ in 0..uc {
            let id = u32b!();
            let x = f32b!();
            let y = f32b!();
            let f = u8b!();
            if f >= 3 || !x.is_finite() || !y.is_finite() {
                return None;
            }
            let job = match u8b!() {
                0 => Job::Villager,
                1 => Job::Warrior,
                2 => Job::Builder,
                3 => Job::Scout,
                _ => Job::Leader,
            };
            let kind = match u8b!() {
                0 => UnitKind::Melee,
                1 => UnitKind::Ranged,
                _ => UnitKind::Heavy,
            };
            let level = u8b!();
            let xp = f32b!();
            let hp = f32b!();
            let maxhp = f32b!();
            let dir = f32b!();
            let dir_t = f32b!();
            let spd = f32b!();
            let idle = u8b!() != 0;
            let cool = f32b!();
            let flash = f32b!();
            let hit_t = f32b!();
            let act = match u8b!() {
                0 => Act::Walk,
                1 => Act::Idle,
                2 => Act::Gather,
                3 => Act::Farm,
                4 => Act::Mine,
                5 => Act::Build,
                6 => Act::Fight,
                7 => Act::Flee,
                _ => Act::Rest,
            };
            let act_t = f32b!();
            let side = f32b!();
            let stuck_t = f32b!();
            let scout_tx = f32b!();
            let scout_ty = f32b!();
            let hero = u8b!() != 0;
            let hero_name = u16b!();
            let kills = u16b!();
            let dead = u8b!() != 0;
            w.units.push(Unit {
                id,
                x,
                y,
                f,
                job,
                kind,
                level,
                xp,
                hp,
                maxhp,
                dir,
                dir_t,
                spd,
                idle,
                cool,
                flash,
                hit_t,
                act,
                act_t,
                side,
                stuck_t,
                still_t: 0.0,
                morale: 65.0,
                rout_t: 0.0,
                awe_t: 0.0,
                crowned: 0.0,
                scout_tx,
                scout_ty,
                hero,
                hero_name,
                kills,
                dead,
                walk_t: 0.0,
                face: 1,
            });
        }
        w.buildings.clear();
        let bc = count!(4096);
        for _ in 0..bc {
            let x = f32b!();
            let y = f32b!();
            let f = u8b!();
            if f >= 3 || !x.is_finite() || !y.is_finite() {
                return None;
            }
            let kind = match u8b!() {
                0 => Kind::House,
                1 => Kind::Granary,
                2 => Kind::Barracks,
                3 => Kind::Shrine,
                4 => Kind::Tower,
                5 => Kind::Wonder,
                6 => Kind::Market,
                _ => Kind::Wall,
            };
            let hp = f32b!();
            let build = f32b!();
            let cool = f32b!();
            w.buildings.push(Building { x, y, f, kind, hp, build, cool });
        }
        w.animals.clear();
        let ac = count!(MAX_ANIMALS);
        for _ in 0..ac {
            let x = f32b!();
            let y = f32b!();
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            let kind = if u8b!() == 0 { AnimalKind::Deer } else { AnimalKind::Wolf };
            let hp = f32b!();
            let dir = f32b!();
            let dir_t = f32b!();
            let flash = f32b!();
            let hunger = f32b!();
            w.animals.push(Animal { x, y, kind, hp, dir, dir_t, flash, hunger });
        }
        for f in 0..3 {
            w.factions[f].wood = f32b!();
            w.factions[f].food = f32b!();
            w.factions[f].stone = f32b!();
            w.factions[f].faith = f32b!();
            for g in 0..3 {
                w.factions[f].rel[g] = f32b!();
            }
            w.factions[f].mood = match u8b!() {
                0 => Mood::Peace,
                1 => Mood::Hungry,
                2 => Mood::Angry,
                _ => Mood::Crusade,
            };
            w.factions[f].cx = f32b!();
            w.factions[f].cy = f32b!();
            w.factions[f].kills = u32b!();
        }
        for f in 0..3 {
            w.outposts[f].clear();
            let oc = count!(16);
            for _ in 0..oc {
                let x = f32b!();
                let y = f32b!();
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                let founded = f32b!();
                let name = strb!();
                w.outposts[f].push(Outpost {
                    x,
                    y,
                    name,
                    founded,
                    house_t: 0.0,
                });
            }
            w.farm_plan[f] = (0..w.outposts[f].len()).map(|_| Vec::new()).collect();
            w.farm_quota[f] = vec![0; w.outposts[f].len()];
        }
        w.log.clear();
        let lc = count!(4096);
        for _ in 0..lc {
            let year = u32b!();
            let tone = u8b!();
            let text = strb!();
            w.log.push(Event { year, tone, text });
        }
        w.continents.clear();
        let cc = count!(64);
        for _ in 0..cc {
            let x = f32b!();
            let y = f32b!();
            let area = u32b!() as usize;
            let name = strb!();
            w.continents.push(Continent { name, x, y, area });
        }
        w.history.clear();
        let hc = count!(100_000);
        for _ in 0..hc {
            let mut h = [0u16; 3];
            for v in h.iter_mut() {
                *v = u16b!();
            }
            w.history.push(h);
        }
        for f in 0..3 {
            w.war_t[f] = f32b!();
            w.wars[f] = u32b!();
            let has = u8b!() != 0;
            w.war_target[f] = if has {
                let x = f32b!();
                let y = f32b!();
                Some((x, y))
            } else {
                None
            };
            let kc = count!(64);
            w.known[f].clear();
            for _ in 0..kc {
                let x = f32b!();
                let y = f32b!();
                let who = u8b!();
                if who >= 3 {
                    return None;
                }
                w.known[f].push((x, y, who));
            }
            w.ambition[f] = f32b!();
        }
        w.goals.clear();
        let gc = count!(64);
        for _ in 0..gc {
            let year = u32b!();
            let done = u8b!() != 0;
            let text = strb!();
            w.goals.push(Goal { year, text, done });
        }
        w.next_id = u32b!();
        w.goal_year = u32b!();
        w.wonder_owner = u8b!();
        w.patron = u8b!();
        if w.wonder_owner > 2 && w.wonder_owner != 255 {
            return None;
        }
        if w.patron > 2 && w.patron != 255 {
            return None;
        }
        for f in 0..3 {
            w.era[f] = u8b!();
            if w.era[f] == 0 || w.era[f] > 3 {
                return None;
            }
        }
        for f in 0..3 {
            w.doctrine[f] = u8b!();
            if w.doctrine[f] > 3 {
                return None;
            }
        }
        for f in 0..3 {
            w.tech[f] = u16b!();
            w.rp[f] = f32b!();
        }
        for f in 0..3 {
            w.war_exhaust[f] = f32b!();
            for g in 0..3 {
                w.trade[f][g] = u8b!() != 0;
            }
        }

        // —— 可选尾部：同盟 / 战报 / 停战冷却 + CRC32 ——
        // 旧存档（PGX5 裸格式）读到这里正好结束，直接接受；带尾部的存档必须过 CRC。
        if o < b.len() {
            need!(9);
            if &b[o..o + 5] != b"PGX5X" {
                return None;
            }
            let tail_len = u32::from_le_bytes([b[o + 5], b[o + 6], b[o + 7], b[o + 8]]) as usize;
            o += 9;
            need!(tail_len + 4);
            let payload = &b[o..o + tail_len];
            let stored = u32::from_le_bytes([
                b[o + tail_len],
                b[o + tail_len + 1],
                b[o + tail_len + 2],
                b[o + tail_len + 3],
            ]);
            if crc32(&b[..o + tail_len]) != stored {
                return None;
            }
            if tail_len < 29 {
                return None;
            }
            let mut t = 0usize;
            for f in 0..3 {
                for g in 0..3 {
                    w.alliance[f][g] = payload[t] != 0;
                    t += 1;
                }
            }
            w.fights = u32::from_le_bytes([payload[t], payload[t + 1], payload[t + 2], payload[t + 3]]);
            t += 4;
            w.deaths = u32::from_le_bytes([payload[t], payload[t + 1], payload[t + 2], payload[t + 3]]);
            t += 4;
            for f in 0..3 {
                w.peace_t[f] = f32::from_le_bytes([
                    payload[t],
                    payload[t + 1],
                    payload[t + 2],
                    payload[t + 3],
                ])
                .max(0.0);
                t += 4;
            }
            o += tail_len + 4;
        }
        if o != b.len() {
            // 既不是干净的旧格式，尾部也没对上：多半是文件被截断或拼接过
            return None;
        }

        w.age = if age.is_finite() { age.max(0.0) } else { 0.0 };
        w.power = if power.is_finite() { power.clamp(0.0, POWER_MAX) } else { POWER_MAX };

        // 道路是「真正的地形」但 road / road_under 两个标记数组不存档：
        // 读档后按地形重建，再跑一次 rebuild_land 把路补齐、把势力范围算回来。
        for i in 0..W * H {
            let is_road = w.terrain[i] == Terrain::Road;
            w.road[i] = is_road as u8;
            // 原始底土无法从存档恢复，统一按草地算；撤路时会退化成草地
            w.road_under[i] = Terrain::Grass as u8;
        }
        w.land_rot = 0;
        w.rebuild_land();
        w.land_t = 1.0;
        w.sample_terrain_bonus();
        w.update_soil();
        w.dirty_all = true;
        // 流场是缓存，目标可能已经变了：清掉让 update_flows 下个 tick 重算
        for f in 0..3 {
            w.flow_dst[f] = None;
            w.flow_t[f] = 0.0;
        }
        w.recount();
        for f in 0..3 {
            if let Some(t) = w.war_target[f] {
                let (cx, cy) = (w.factions[f].cx, w.factions[f].cy);
                w.army_path[f] = w.find_path(cx, cy, t.0, t.1);
                w.army_wp[f] = 0;
            }
        }
        let _ = o;
        Some(w)
    }
}
