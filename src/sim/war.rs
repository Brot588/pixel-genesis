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
            if g == f || self.army_size[g] < 3 || self.alliance[f][g] {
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

    /// 从某个坐标看最近的敌方军团（用于野战迎击，而不是只看首都周边）
    pub(crate) fn enemy_army_from(&self, f: usize, x: f32, y: f32, radius: f32) -> Option<(f32, f32)> {
        let mut best = None;
        let mut bd = radius;
        for g in 0..3 {
            if g == f || self.army_size[g] < 3 || self.alliance[f][g] {
                continue;
            }
            let (ax, ay) = self.army_pos[g];
            let d = ((ax - x).powi(2) + (ay - y).powi(2)).sqrt();
            if d < bd {
                bd = d;
                best = Some((ax, ay));
            }
        }
        best
    }

    /// 军团流场：从目标反推 BFS，每个格子记录到目标的步数。
    /// 局部转向会在水湾、山坳里来回打转；流场能保证军队绕过去。
    pub(crate) fn update_flows(&mut self, dt: f32) {
        for f in 0..3 {
            self.flow_t[f] = (self.flow_t[f] - dt).max(0.0);
            let Some((tx, ty)) = self.war_target[f] else {
                continue;
            };
            let tx = (tx as usize).min(W - 1);
            let ty = (ty as usize).min(H - 1);
            let dst = (tx as u16, ty as u16);
            if self.flow_t[f] > 0.0 && self.flow_dst[f] == Some(dst) {
                continue;
            }
            // 目标点若在建筑/不可走地块上，找最近的可走格
            let mut start = ty * W + tx;
            if !self.terrain[start].passable() {
                let mut found = None;
                'search: for r in 1..6i32 {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            let nx = tx as i32 + dx;
                            let ny = ty as i32 + dy;
                            if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                                continue;
                            }
                            let j = ny as usize * W + nx as usize;
                            if self.terrain[j].passable() {
                                found = Some(j);
                                break 'search;
                            }
                        }
                    }
                }
                match found {
                    Some(j) => start = j,
                    None => continue,
                }
            }
            // 原地重置复用上一轮的缓冲：战争期间每 0.8 秒、每族一次全图 BFS，
            // 每次新分配 128KB 纯属浪费。
            let terrain = &self.terrain;
            let dist = &mut self.flow[f];
            dist.fill(u16::MAX);
            let mut q = std::collections::VecDeque::with_capacity(8192);
            dist[start] = 0;
            q.push_back(start);
            while let Some(i) = q.pop_front() {
                let d = dist[i];
                if d >= 3500 {
                    continue;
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
                    if dist[j] != u16::MAX || !terrain[j].passable() {
                        continue;
                    }
                    if dx != 0 && dy != 0 {
                        if !terrain[y * W + nx as usize].passable()
                            || !terrain[ny as usize * W + x].passable()
                        {
                            continue;
                        }
                    }
                    dist[j] = d + 1;
                    q.push_back(j);
                }
            }
            self.flow_dst[f] = Some(dst);
            self.flow_t[f] = 0.8;
        }
    }

    /// 沿着流场往目标走一格；不可达时返回 None
    pub(crate) fn flow_step(&self, x: f32, y: f32, f: usize) -> Option<(f32, f32)> {
        if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 {
            return None;
        }
        let i = (y as usize) * W + (x as usize);
        let d = self.flow[f][i];
        if d == u16::MAX {
            return None;
        }
        let ux = x as i32;
        let uy = y as i32;
        let mut best = d;
        let mut out = None;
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
            let nx = ux + dx;
            let ny = uy + dy;
            if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                continue;
            }
            let j = ny as usize * W + nx as usize;
            if self.flow[f][j] < best {
                best = self.flow[f][j];
                out = Some((nx as f32 + 0.5, ny as f32 + 0.5));
            }
        }
        out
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
                if army < 5 || food < 12.0 || self.war_exhaust[f] > 100.0 {
                    self.stand_down(f, 60.0);
                    self.log(1, format!("{}议会决定停战，撤军回城。", FACTION_CN[f]));
                }
                continue;
            }

            // 贸易协定：关系回暖的台阶，也让结盟不再完全不可达
            if self.age > 2.0 * YEAR && self.war_target[f].is_none() {
                for g in 0..3 {
                    if g == f
                        || self.alliance[f][g]
                        || self.trade[f][g]
                        || self.war_target[g].is_some()
                    {
                        continue;
                    }
                    if self.factions[f].rel[g] > 8.0 && self.rng.f32() < 0.25 {
                        let trade_mult = if self.tech[f] & T_TRADE != 0 { 1.5 } else { 1.0 };
                        let fd = (self.factions[f].food * 0.05 * trade_mult).min(35.0);
                        let wd = (self.factions[f].wood * 0.05 * trade_mult).min(35.0);
                        self.factions[f].food = (self.factions[f].food - fd).max(0.0);
                        self.factions[g].food = (self.factions[g].food + fd).min(600.0);
                        self.factions[f].wood = (self.factions[f].wood - wd).max(0.0);
                        self.factions[g].wood = (self.factions[g].wood + wd).min(WOOD_MAX);
                        self.trade[f][g] = true;
                        self.trade[g][f] = true;
                        self.factions[f].rel[g] += 10.0;
                        self.factions[g].rel[f] += 10.0;
                        if self.tech[f] & T_TRADE != 0 {
                            self.factions[f].rel[g] += 2.0;
                            self.factions[g].rel[f] += 2.0;
                        }
                        self.log(1, format!("{}与{}签订贸易协定。", FACTION_CN[f], FACTION_CN[g]));
                    }
                }
            }
            // —— 外交 ——
            // 结盟很贵：要多年和平、双方好感 > 40，而且每族最多一个盟友。
            // 原来的 12 点门槛会让三族在第 2 年就互相结盟，世界直接失去冲突。
            if self.age > 2.0 * YEAR {
                for g in 0..3 {
                    if g == f || self.alliance[f][g] {
                        continue;
                    }
                    let f_allies = self.alliance[f].iter().filter(|a| **a).count();
                    let g_allies = self.alliance[g].iter().filter(|a| **a).count();
                    let warm = |a: f32, b: f32| a > 40.0 && b > 40.0
                        || (self.trade[f][g] && a > 25.0 && b > 25.0);
                    if f_allies == 0
                        && g_allies == 0
                        && warm(self.factions[f].rel[g], self.factions[g].rel[f])
                        && self.war_target[f].is_none()
                        && self.war_target[g].is_none()
                    {
                        self.alliance[f][g] = true;
                        self.alliance[g][f] = true;
                        self.log(1, format!("{}与{}结为同盟。", FACTION_CN[f], FACTION_CN[g]));
                    }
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
                        self.stand_down(g, 45.0);
                        self.factions[g].rel[h] += 12.0;
                        self.factions[h].rel[g] += 12.0;
                        self.log(1, format!("{}出面调停，{}暂时收兵。", FACTION_CN[f], FACTION_CN[g]));
                    }
                }
            }

            if !has_leader || pop < 10 || self.known[f].is_empty() {
                continue;
            }
            // 刚收兵：休战期内不再提开战议案
            if self.peace_t[f] > 0.0 {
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
            for g in 0..3 {
                if g != f && self.factions[f].rel[g] < worst {
                    worst = self.factions[f].rel[g];
                }
            }
            let mood = self.factions[f].mood;
            let hungry = food < 25.0;
            let ambitious = self.ambition[f] > 0.42 && army >= 6;
            let want = army >= 6 && (worst < -8.0 || mood != Mood::Peace || ambitious);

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
