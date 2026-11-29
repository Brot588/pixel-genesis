//! 存档：自定义二进制格式，读档时逐字段还原。

use super::*;

impl World {
    pub fn save_to(&self, path: &str) -> std::io::Result<()> {
        use std::io::Write;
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
        let mut file = std::fs::File::create(path)?;
        file.write_all(&b)
    }

    /// 读档入口：损坏或旧版本的存档不会把游戏搞崩，直接返回 None
    pub fn load_from(path: &str) -> Option<World> {
        let data = std::fs::read(path).ok()?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| World::load_bytes(&data)))
            .ok()
            .flatten()
    }

    fn load_bytes(b: &[u8]) -> Option<World> {
        if b.len() < 8 || &b[0..4] != b"PGX5" {
            return None;
        }
        let mut o = 4usize;
        macro_rules! u32b {
            () => {{
                let v = u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                o += 4;
                v
            }};
        }
        macro_rules! u16b {
            () => {{
                let v = u16::from_le_bytes([b[o], b[o + 1]]);
                o += 2;
                v
            }};
        }
        macro_rules! u64b {
            () => {{
                let mut t = [0u8; 8];
                t.copy_from_slice(&b[o..o + 8]);
                o += 8;
                u64::from_le_bytes(t)
            }};
        }
        macro_rules! f32b {
            () => {{
                let mut t = [0u8; 4];
                t.copy_from_slice(&b[o..o + 4]);
                o += 4;
                f32::from_le_bytes(t)
            }};
        }
        macro_rules! u8b {
            () => {{
                let v = b[o];
                o += 1;
                v
            }};
        }
        macro_rules! strb {
            () => {{
                let n = u16b!() as usize;
                let s = String::from_utf8_lossy(&b[o..o + n]).to_string();
                o += n;
                s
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
            let t = match v {
                0 => Terrain::Water,
                1 => Terrain::Sand,
                2 => Terrain::Grass,
                3 => Terrain::Farm,
                4 => Terrain::Forest,
                5 => Terrain::Rock,
                6 => Terrain::Snow,
                _ => Terrain::Ash,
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
        let uc = u32b!() as usize;
        for _ in 0..uc {
            let id = u32b!();
            let x = f32b!();
            let y = f32b!();
            let f = u8b!();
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
            });
        }
        w.buildings.clear();
        let bc = u32b!() as usize;
        for _ in 0..bc {
            let x = f32b!();
            let y = f32b!();
            let f = u8b!();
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
        let ac = u32b!() as usize;
        for _ in 0..ac {
            let x = f32b!();
            let y = f32b!();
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
            let oc = u32b!() as usize;
            for _ in 0..oc {
                let x = f32b!();
                let y = f32b!();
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
        let lc = u32b!() as usize;
        for _ in 0..lc {
            let year = u32b!();
            let tone = u8b!();
            let text = strb!();
            w.log.push(Event { year, tone, text });
        }
        w.continents.clear();
        let cc = u32b!() as usize;
        for _ in 0..cc {
            let x = f32b!();
            let y = f32b!();
            let area = u32b!() as usize;
            let name = strb!();
            w.continents.push(Continent { name, x, y, area });
        }
        w.history.clear();
        let hc = u32b!() as usize;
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
            let kc = u32b!() as usize;
            w.known[f].clear();
            for _ in 0..kc {
                let x = f32b!();
                let y = f32b!();
                let who = u8b!();
                w.known[f].push((x, y, who));
            }
            w.ambition[f] = f32b!();
        }
        w.goals.clear();
        let gc = u32b!() as usize;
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
        for f in 0..3 {
            w.era[f] = u8b!();
        }
        for f in 0..3 {
            w.doctrine[f] = u8b!();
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
        w.age = age;
        w.power = power;
        w.dirty_all = true;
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
