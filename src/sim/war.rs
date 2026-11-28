//! 战争：议会表决、军团调度、目标评估。

use super::*;

impl World {
    pub(crate) fn enemy_building_near(&self, f: u8, x: f32, y: f32, maxd: f32) -> Option<(f32, f32, usize)> {
        let mut best = None;
        let mut bd = maxd;
        for (i, b) in self.buildings.iter().enumerate() {
            if b.f == f {
                continue;
            }
            let d = ((b.x - x).powi(2) + (b.y - y).powi(2)).sqrt();
            if d < bd {
                bd = d;
                best = Some((b.x, b.y, i));
            }
        }
        best
    }

    pub(crate) fn enemy_army_near(&self, f: usize, radius: f32) -> Option<(f32, f32)> {
        let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
        let mut best = None;
        let mut bd = radius;
        for g in 0..3 {
            if g == f || self.army_size[g] < 3 {
                continue;
            }
            let (ax, ay) = self.army_pos[g];
            let d = ((ax - cx).powi(2) + (ay - cy).powi(2)).sqrt();
            if d < bd {
                bd = d;
                best = Some((ax, ay));
            }
        }
        best
    }

    /// 军团用的粗路径：BFS 找一条绕开水和山的路线，再抽稀成路点
    pub(crate) fn find_path(&self, sx: f32, sy: f32, gx: f32, gy: f32) -> Vec<(f32, f32)> {
        let sx = sx.clamp(0.5, W as f32 - 1.5) as usize;
        let sy = sy.clamp(0.5, H as f32 - 1.5) as usize;
        let gx = gx.clamp(0.5, W as f32 - 1.5) as usize;
        let gy = gy.clamp(0.5, H as f32 - 1.5) as usize;
        let start = sy * W + sx;
        let goal = gy * W + gx;
        if !self.terrain[start].passable() || !self.terrain[goal].passable() {
            return Vec::new();
        }
        let mut from = vec![u32::MAX; W * H];
        let mut q = std::collections::VecDeque::new();
        from[start] = start as u32;
        q.push_back(start);
        let mut found = false;
        while let Some(i) = q.pop_front() {
            if i == goal {
                found = true;
                break;
            }
            let x = i % W;
            let y = i / W;
            for (dx, dy) in [
                (1i32, 0i32),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
            ] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let j = ny as usize * W + nx as usize;
                if from[j] != u32::MAX || !self.terrain[j].passable() {
                    continue;
                }
                if dx != 0 && dy != 0 {
                    if !self.terrain[y * W + nx as usize].passable()
                        || !self.terrain[ny as usize * W + x].passable()
                    {
                        continue;
                    }
                }
                from[j] = i as u32;
                q.push_back(j);
            }
        }
        if !found {
            return Vec::new();
        }
        let mut path = Vec::new();
        let mut cur = goal;
        while cur != start {
            path.push(((cur % W) as f32 + 0.5, (cur / W) as f32 + 0.5));
            cur = from[cur] as usize;
        }
        path.reverse();
        path.into_iter().step_by(2).collect()
    }

    pub(crate) fn update_army(&mut self) {
        for f in 0..3 {
            let (mut sx, mut sy, mut n) = (0.0f32, 0.0f32, 0usize);
            for u in &self.units {
                if u.dead || u.f as usize != f {
                    continue;
                }
                if u.job == Job::Warrior || u.job == Job::Leader {
                    sx += u.x;
                    sy += u.y;
                    n += 1;
                }
            }
            if n > 0 {
                self.army_pos[f] = (sx / n as f32, sy / n as f32);
            }
            self.army_size[f] = n;
            let mut hps = 0.0f32;
            for u in &self.units {
                if !u.dead && u.f as usize == f && (u.job == Job::Warrior || u.job == Job::Leader) {
                    hps += (u.hp / u.maxhp).clamp(0.0, 1.0);
                }
            }
            if n > 0 {
                self.army_hp[f] = hps / n as f32;
            }

            // 前锋：离当前路点最近的那名战士
            let wp = self.army_path[f].get(self.army_wp[f]).copied();
            if let Some((wx, wy)) = wp {
                let mut best = f32::MAX;
                let mut bx = self.army_pos[f].0;
                let mut by = self.army_pos[f].1;
                for u in &self.units {
                    if u.dead || u.f as usize != f {
                        continue;
                    }
                    if u.job != Job::Warrior && u.job != Job::Leader {
                        continue;
                    }
                    let d = ((u.x - wx).powi(2) + (u.y - wy).powi(2)).sqrt();
                    if d < best {
                        best = d;
                        bx = u.x;
                        by = u.y;
                    }
                }
                self.army_lead[f] = (bx, by);
            }
        }
    }

    /// 议会：有首领、有敌情时才开会，投票决定打不打、要不要停战
    pub(crate) fn council(&mut self, dt: f32) {
        for f in 0..3 {
            self.council_t[f] -= dt;
            if self.council_t[f] > 0.0 {
                continue;
            }
            self.council_t[f] = self.rng.range(24.0, 38.0);

            let pop = self.counts[f];
            let mut has_leader = self
                .units
                .iter()
                .any(|u| !u.dead && u.f as usize == f && u.job == Job::Leader);
            // 首领战死：推举一个资历最老的战士接班
            if !has_leader && pop >= 10 {
                let mut best: Option<(f32, usize)> = None;
                for (i, u) in self.units.iter().enumerate() {
                    if u.dead || u.f as usize != f || u.job == Job::Scout {
                        continue;
                    }
                    if best.map(|(x, _)| u.xp > x).unwrap_or(true) {
                        best = Some((u.xp, i));
                    }
                }
                if let Some((_, i)) = best {
                    self.units[i].job = Job::Leader;
                    self.units[i].crowned = self.age;
                    self.units[i].maxhp = Unit::max_hp(self.units[i].level, false);
                    has_leader = true;
                    let nm = self.rng.below(8);
                    self.units[i].hero_name = (f * 16 + nm) as u16;
                    self.log(0, format!("{}推举了新的首领。", FACTION_CN[f]));
                }
            }
            let army = self
                .units
                .iter()
                .filter(|u| !u.dead && u.f as usize == f && (u.job == Job::Warrior || u.level >= 2))
                .count();
            let food = self.factions[f].food;

            if self.war_target[f].is_some() {
                if army < 5 || food < 12.0 {
                    self.war_target[f] = None;
                    self.war_t[f] = 0.0;
                    for g in 0..3 {
                        if g != f {
                            self.factions[f].rel[g] += 28.0;
                            self.factions[g].rel[f] += 12.0;
                        }
                    }
                    self.log(1, format!("{}议会决定停战，撤军回城。", FACTION_CN[f]));
                }
                continue;
            }

            // —— 外交 ——
            for g in 0..3 {
                if g == f || self.alliance[f][g] {
                    continue;
                }
                if self.factions[f].rel[g] > 12.0
                    && self.factions[g].rel[f] > 12.0
                    && self.war_target[f].is_none()
                    && self.war_target[g].is_none()
                {
                    self.alliance[f][g] = true;
                    self.alliance[g][f] = true;
                    self.log(1, format!("{}与{}结为同盟。", FACTION_CN[f], FACTION_CN[g]));
                }
            }
            if self.war_target[f].is_none() {
                for g in 0..3 {
                    if g == f || self.alliance[f][g] {
                        continue;
                    }
                    if self.factions[f].rel[g] < -30.0
                        && (self.army_size[f] as f32) < (self.army_size[g] as f32) * 0.75
                        && self.factions[f].food > 60.0
                    {
                        let fd = self.factions[f].food * 0.15;
                        let wd = self.factions[f].wood * 0.12;
                        self.factions[f].food -= fd;
                        self.factions[f].wood -= wd;
                        self.factions[g].food += fd;
                        self.factions[g].wood += wd;
                        self.factions[f].rel[g] += 18.0;
                        self.factions[g].rel[f] += 8.0;
                        self.log(1, format!("{}向{}纳贡求和。", FACTION_CN[f], FACTION_CN[g]));
                        break;
                    }
                }
            }
            for g in 0..3 {
                if g == f {
                    continue;
                }
                for h in 0..3 {
                    if h == f || h == g {
                        continue;
                    }
                    if self.war_target[g].is_some()
                        && self.factions[f].rel[g] > 20.0
                        && self.factions[f].rel[h] > 20.0
                        && self.war_target[f].is_none()
                        && self.rng.f32() < 0.3
                    {
                        self.war_target[g] = None;
                        self.war_t[g] = 0.0;
                        self.army_path[g].clear();
                        self.factions[g].rel[h] += 12.0;
                        self.factions[h].rel[g] += 12.0;
                        self.log(1, format!("{}出面调停，{}暂时收兵。", FACTION_CN[f], FACTION_CN[g]));
                    }
                }
            }

            if !has_leader || pop < 10 || self.known[f].is_empty() {
                continue;
            }

            // 按战略价值挑目标：近、弱、有仇、富
            let mut best: Option<(f32, f32, usize)> = None;
            let mut bs = f32::MIN;
            for k in &self.known[f] {
                let (kx, ky, kf) = (k.0, k.1, k.2 as usize);
                if kf == f || self.alliance[f][kf] {
                    continue;
                }
                let d = ((kx - self.factions[f].cx).powi(2) + (ky - self.factions[f].cy).powi(2)).sqrt();
                let enemy_army = self.army_size[kf] as f32;
                let rel = self.factions[f].rel[kf];
                let rich = self
                    .buildings
                    .iter()
                    .filter(|b| b.f as usize == kf && (b.x - kx).hypot(b.y - ky) < 12.0)
                    .count() as f32;
                let score = -d * 0.35 - enemy_army * 0.9 - rel * 0.25 + rich * 1.6;
                if score > bs {
                    bs = score;
                    best = Some((kx, ky, kf));
                }
            }
            let (tx, ty, tgt_f) = match best {
                Some(v) => v,
                None => continue,
            };
            let target = (tx, ty);
            let dist = ((target.0 - self.factions[f].cx).powi(2)
                + (target.1 - self.factions[f].cy).powi(2))
            .sqrt();
            if dist < 8.0 {
                continue;
            }
            let mut worst = 0.0f32;
            let mut worst_g = 0usize;
            for g in 0..3 {
                if g != f && self.factions[f].rel[g] < worst {
                    worst = self.factions[f].rel[g];
                    worst_g = g;
                }
            }
            let mood = self.factions[f].mood;
            let hungry = food < 25.0;
            let ambitious = self.ambition[f] > 0.42 && army >= 6;
            let want = army >= 6 && (worst < -12.0 || mood != Mood::Peace || ambitious);

            let votes_for = army / 2
                + if mood != Mood::Peace { 2 } else { 0 }
                + if self.ambition[f] > 0.7 { 2 } else { 0 };
            let votes_against = pop / 18 + if hungry { 2 } else { 1 };

            if want && votes_for > votes_against {
                let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
                let path = self.find_path(cx, cy, target.0, target.1);
                if path.is_empty() {
                    self.log(0, format!("{}议会决定开战，但找不到通往目标的路线。", FACTION_CN[f]));
                    continue;
                }
                self.army_path[f] = path;
                self.army_wp[f] = 0;
                self.war_target[f] = Some(target);
                self.war_t[f] = 0.0;
                self.wars[f] += 1;
                // 盟友跟着出兵
                for g in 0..3 {
                    if g == f || !self.alliance[f][g] || self.war_target[g].is_some() {
                        continue;
                    }
                    if self.army_size[g] < 6 {
                        continue;
                    }
                    let camp = self
                        .known[g]
                        .iter()
                        .find(|k| k.2 as usize == tgt_f)
                        .copied();
                    if let Some(k) = camp {
                        let (gx, gy) = (self.factions[g].cx, self.factions[g].cy);
                        let gp = self.find_path(gx, gy, k.0, k.1);
                        if !gp.is_empty() {
                            self.army_path[g] = gp;
                            self.army_wp[g] = 0;
                            self.war_target[g] = Some((k.0, k.1));
                            self.war_t[g] = 0.0;
                            self.log(1, format!("{}作为盟友参战。", FACTION_CN[g]));
                        }
                    }
                }
                for g in 0..3 {
                    if g != f {
                        self.factions[f].rel[g] -= 30.0;
                        self.factions[g].rel[f] -= 40.0;
                    }
                }
                self.log(
                    2,
                    format!(
                        "{}议会在首领主持下以 {}-{} 通过开战，目标：{}的营地。",
                        FACTION_CN[f],
                        votes_for,
                        votes_against,
                        FACTION_CN[tgt_f]
                    ),
                );
            } else if self.rng.f32() < 0.55 {
                self.log(
                    0,
                    format!("{}议会否决了开战提案（{}-{}），继续备战。", FACTION_CN[f], votes_for, votes_against),
                );
            }
        }
    }
}
