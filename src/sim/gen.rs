//! 创世：地形骨架、河流、大陆命名、族群安置。

use super::*;

impl World {
    pub fn generate(&mut self) {
        self.units.clear();
        self.buildings.clear();
        self.animals.clear();
        self.particles.clear();
        self.burning.clear();
        self.log.clear();
        self.history.clear();
        self.dirty.clear();
        self.dirty_all = true;
        self.age = 0.0;
        self.shake = 0.0;
        self.flash = 0.0;
        self.power = POWER_MAX;
        self.fights = 0;
        self.deaths = 0;
        self.known = vec![Vec::new(); 3];
        self.farm_plan = [Vec::new(), Vec::new(), Vec::new()];
        self.farm_quota = [Vec::new(), Vec::new(), Vec::new()];
        self.outposts = [Vec::new(), Vec::new(), Vec::new()];
        self.expand_t = 20.0;
        self.plan_t = 2.0;
        self.plan_log_t = [0.0; 3];
        self.war_target = [None; 3];
        self.army_size = [0; 3];
        self.council_t = [12.0, 18.0, 24.0];
        self.wars = [0; 3];
        self.war_t = [0.0; 3];
        self.army_path = [Vec::new(), Vec::new(), Vec::new()];
        self.army_wp = [0; 3];
        self.flow_dst = [None; 3];
        self.flow_t = [0.0; 3];
        self.ambition = [
            self.rng.range(0.25, 0.95),
            self.rng.range(0.25, 0.95),
            self.rng.range(0.25, 0.95),
        ];
        self.drought = 0.0;
        self.plague = 0.0;
        self.event_t = 45.0;
        self.hist_t = 0.0;
        self.hero_count = [0; 3];
        self.factions = [Faction {
            wood: 30.0,
            food: 120.0,
            stone: 10.0,
            faith: 55.0,
            rel: [0.0; 3],
            kills: 0,
            mood: Mood::Peace,
            cx: 0.0,
            cy: 0.0,
        }; 3];
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407)
            | 1;
        self.rng = Rng::new(self.seed);

        let mut done = false;
        for _ in 0..5 {
            if self.sculpt() {
                done = true;
                break;
            }
        }
        if !done {
            self.flat_fallback();
        }
        self.farm_owner.iter_mut().for_each(|o| *o = 0);
        self.fert = vec![100; W * H];
        self.rock_hp = self
            .terrain
            .iter()
            .map(|t| if *t == Terrain::Rock { 100 } else { 0 })
            .collect();
        self.name_continents();
        self.goals = vec![
            Goal { year: 5, text: "三族都还活着".into(), done: false },
            Goal { year: 10, text: "任何一个文明人口达到 100".into(), done: false },
            Goal { year: 15, text: "至少两族的信仰高于 45".into(), done: false },
            Goal { year: 20, text: "建成一座奇观".into(), done: false },
            Goal { year: 25, text: "世界人口达到 300".into(), done: false },
        ];
        self.seed_factions();
        self.recount();
        let where_ = self
            .continents
            .first()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "无名之地".to_string());
        self.log(0, format!("创世：三族在「{}」落脚。", where_));
    }

    /// 刻一块大陆：域扭曲的低频骨架 + 海岸细节 + 山脊 + 离岸岛 + 河流

    pub(crate) fn sculpt(&mut self) -> bool {
        let kind = self.rng.below(4);
        let scale = match kind {
            0 => 88.0,
            1 => 66.0,
            2 => 78.0,
            _ => 54.0,
        };
        let sea_pct = match kind {
            0 => 0.34,
            1 => 0.40,
            2 => 0.42,
            _ => 0.46,
        };
        let warp = self.rng.range(26.0, 62.0);
        let mtn_scale = self.rng.range(22.0, 36.0);
        let mtn_amount = self.rng.range(0.32, 0.58);
        let ox = self.rng.range(0.0, 400.0);
        let oy = self.rng.range(0.0, 400.0);
        let twist = self.rng.range(0.0, std::f32::consts::TAU);

        let mut heights = vec![0f32; W * H];
        for y in 0..H {
            for x in 0..W {
                let fx = x as f32;
                let fy = y as f32;
                // 域扭曲：把大陆边缘拧出海湾和半岛
                let wx = (noise2(fx / 46.0 + ox + 1.3, fy / 46.0 + oy + 7.7) - 0.5) * warp;
                let wy = (noise2(fx / 46.0 + ox + 5.1, fy / 46.0 + oy + 2.4) - 0.5) * warp;
                let px = fx + wx;
                let py = fy + wy;

                // 大陆骨架（很低频）
                let cont = fbm(px / scale + ox, py / scale + oy);
                // 海岸细节
                let coast = fbm(px / 22.0 + 41.0, py / 22.0 + 17.0) - 0.5;
                // 山脊：各向异性的脊状噪声，沿某个方向拉成山脉
                let (sx, cx) = twist.sin_cos();
                let mx = px * cx - py * sx;
                let my = px * sx + py * cx;
                let r = 1.0
                    - ((noise2(mx / (mtn_scale * 0.55) + 7.0, my / (mtn_scale * 1.6) + 13.0) - 0.5)
                        * 2.0)
                        .abs();
                let ridge = r * r;
                let inland = ((cont - 0.38) * 2.6).clamp(0.0, 1.0);

                heights[y * W + x] = cont + coast * 0.24 + ridge * mtn_amount * inland;
            }
        }

        // 边缘衰减：只压最外一圈，保证四面是海，又不把大陆压成圆角矩形
        for y in 0..H {
            for x in 0..W {
                let edge = x.min(y).min(W - 1 - x).min(H - 1 - y) as f32;
                let wob = noise2(x as f32 * 0.05 + 9.0, y as f32 * 0.05 + 3.0);
                let e = edge * (0.5 + 1.1 * wob);
                let k = ((12.0 - e) / 12.0).clamp(0.0, 1.0);
                heights[y * W + x] -= k * k * 2.6;
            }
        }

        let mut sorted = heights.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let q = |p: f32| sorted[((p * (sorted.len() - 1) as f32) as usize).min(sorted.len() - 1)];
        let t_sea = q(sea_pct);
        let t_sand = q(sea_pct + 0.045);
        let t_rock = q(0.905);
        let t_snow = q(0.972);

        for y in 0..H {
            for x in 0..W {
                let e = heights[y * W + x];
                // 纬度：越靠南北越冷
                let cold = ((y as f32 / H as f32 - 0.5).abs() * 2.0 - 0.55).max(0.0) * 2.2;
                let forest_th = 0.515 + cold * 0.05;
                let t = if e < t_sea {
                    Terrain::Water
                } else if e < t_sand {
                    Terrain::Sand
                } else if e > t_snow {
                    Terrain::Snow
                } else if e > t_rock {
                    if cold > 0.62 {
                        Terrain::Snow
                    } else {
                        Terrain::Rock
                    }
                } else if fbm(x as f32 / 10.0 + 41.0, y as f32 / 10.0 + 17.0) > forest_th {
                    Terrain::Forest
                } else if cold > 0.55 && self.rng.f32() < 0.25 {
                    Terrain::Snow
                } else {
                    Terrain::Grass
                };
                self.terrain[y * W + x] = t;
            }
        }

        // 离岸岛：从陆地往海里走一段，放几座小岛
        for _ in 0..(4 + self.rng.below(5)) {
            let mut x = self.rng.below(W);
            let mut y = self.rng.below(H);
            if self.terrain[y * W + x] == Terrain::Water {
                continue;
            }
            let ang = self.rng.range(0.0, std::f32::consts::TAU);
            for _ in 0..40 {
                let nx = x as f32 + ang.cos() * 2.0;
                let ny = y as f32 + ang.sin() * 2.0;
                if nx < 1.0 || ny < 1.0 || nx >= W as f32 - 1.0 || ny >= H as f32 - 1.0 {
                    break;
                }
                x = nx as usize;
                y = ny as usize;
                if self.terrain[y * W + x] == Terrain::Water {
                    break;
                }
            }
            let cx = x as f32 + ang.cos() * self.rng.range(4.0, 14.0);
            let cy = y as f32 + ang.sin() * self.rng.range(4.0, 14.0);
            let rad = self.rng.range(2.0, 5.5);
            for yy in (cy - rad - 2.0) as i32..=(cy + rad + 2.0) as i32 {
                for xx in (cx - rad - 2.0) as i32..=(cx + rad + 2.0) as i32 {
                    if xx < 2 || yy < 2 || xx >= W as i32 - 2 || yy >= H as i32 - 2 {
                        continue;
                    }
                    let d = ((xx as f32 - cx).powi(2) + (yy as f32 - cy).powi(2)).sqrt();
                    let wob = noise2(xx as f32 * 0.35, yy as f32 * 0.35) * 1.6;
                    if d + wob < rad {
                        let i = yy as usize * W + xx as usize;
                        if self.terrain[i] == Terrain::Water {
                            self.terrain[i] = if d > rad - 1.2 { Terrain::Sand } else { Terrain::Grass };
                        }
                    }
                }
            }
        }

        // 河流：从高地顺坡入海
        for _ in 0..(5 + self.rng.below(4)) {
            let mut px = self.rng.below(W);
            let mut py = self.rng.below(H);
            for _ in 0..64 {
                if heights[py * W + px] > t_rock {
                    break;
                }
                px = self.rng.below(W);
                py = self.rng.below(H);
            }
            for _ in 0..900 {
                let i = py * W + px;
                if self.terrain[i] == Terrain::Water {
                    break;
                }
                if self.terrain[i] != Terrain::Rock && self.terrain[i] != Terrain::Snow {
                    self.terrain[i] = Terrain::Water;
                }
                let (mut bx, mut by, mut bh) = (px as i32, py as i32, heights[i]);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = px as i32 + dx;
                        let ny = py as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        let h = heights[ny as usize * W + nx as usize];
                        if h < bh {
                            bh = h;
                            bx = nx;
                            by = ny;
                        }
                    }
                }
                if bx == px as i32 && by == py as i32 {
                    px = (px as i32 + if self.rng.f32() < 0.5 { 1 } else { -1 })
                        .clamp(0, W as i32 - 1) as usize;
                    py = (py as i32 + if self.rng.f32() < 0.5 { 1 } else { -1 })
                        .clamp(0, H as i32 - 1) as usize;
                } else {
                    px = bx as usize;
                    py = by as usize;
                }
            }
        }

        // 最外三格强制是海，保证四面环海
        for y in 0..H {
            for x in 0..W {
                if x < 3 || y < 3 || x >= W - 3 || y >= H - 3 {
                    self.terrain[y * W + x] = Terrain::Water;
                }
            }
        }

        let land = self.terrain.iter().filter(|t| t.passable()).count();
        land > W * H * 30 / 100
    }


    pub(crate) fn flat_fallback(&mut self) {
        for y in 0..H {
            for x in 0..W {
                let edge = x < 4 || y < 4 || x >= W - 4 || y >= H - 4;
                let i = y * W + x;
                self.terrain[i] = if edge {
                    Terrain::Water
                } else if fbm(x as f32 / 11.0, y as f32 / 11.0) > 0.58 {
                    Terrain::Forest
                } else {
                    Terrain::Grass
                };
            }
        }
    }

    /// 洪水填充找出所有陆地连通块，给最大的几块起名字

    pub(crate) fn name_continents(&mut self) {
        let mut comp = vec![0u32; W * H];
        let mut sizes: Vec<(usize, f32, f32)> = Vec::new();
        let mut next = 0u32;
        let mut stack: Vec<usize> = Vec::new();

        for start in 0..W * H {
            if comp[start] != 0 || !self.terrain[start].passable() {
                continue;
            }
            next += 1;
            comp[start] = next;
            stack.clear();
            stack.push(start);
            let (mut size, mut sx, mut sy) = (0usize, 0f64, 0f64);
            while let Some(i) = stack.pop() {
                size += 1;
                let x = i % W;
                let y = i / W;
                sx += x as f64;
                sy += y as f64;
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                        continue;
                    }
                    let j = ny as usize * W + nx as usize;
                    if comp[j] == 0 && self.terrain[j].passable() {
                        comp[j] = next;
                        stack.push(j);
                    }
                }
            }
            if size > 250 {
                sizes.push((size, (sx / size as f64) as f32, (sy / size as f64) as f32));
            }
        }
        sizes.sort_by(|a, b| b.0.cmp(&a.0));
        self.continents.clear();
        for (size, cx, cy) in sizes.iter().take(4) {
            let a = NAME_A[self.rng.below(NAME_A.len())];
            let b = NAME_B[self.rng.below(NAME_B.len())];
            let c = NAME_C[self.rng.below(NAME_C.len())];
            self.continents.push(Continent {
                name: format!("{}{}{}", a, b, c),
                x: *cx,
                y: *cy,
                area: *size,
            });
        }
        // 把主大陆记下来，出生点只放在这里
        self.main_land = comp.clone();
        self.main_id = 0;
        if let Some(first) = sizes.first() {
            // 找主大陆的编号
            let mut best = 0u32;
            let mut best_area = 0usize;
            let mut counts = std::collections::HashMap::new();
            for i in 0..W * H {
                if comp[i] != 0 {
                    *counts.entry(comp[i]).or_insert(0usize) += 1;
                }
            }
            for (id, n) in counts {
                if n > best_area {
                    best_area = n;
                    best = id;
                }
            }
            self.main_id = best;
            let _ = first;
        }
    }


    fn place_stem(&mut self) -> String {
        let a = NAME_A[self.rng.below(NAME_A.len())];
        let b = NAME_B[self.rng.below(NAME_B.len())];
        format!("{a}{b}")
    }

    pub(crate) fn seed_factions(&mut self) {
        let mut spots: Vec<(f32, f32)> = Vec::new();
        let mut guard = 0;
        while spots.len() < 3 && guard < 20000 {
            guard += 1;
            let x = self.rng.range(10.0, W as f32 - 10.0);
            let y = self.rng.range(10.0, H as f32 - 10.0);
            if !self.pass_at(x, y) || !self.pass_at(x + 2.0, y) || !self.pass_at(x, y + 2.0) {
                continue;
            }
            if !self.main_land.is_empty() {
                let i = (y as usize) * W + x as usize;
                if self.main_land[i] != self.main_id {
                    continue;
                }
            }
            if spots
                .iter()
                .any(|s| ((s.0 - x).powi(2) + (s.1 - y).powi(2)).sqrt() < 42.0)
            {
                continue;
            }
            spots.push((x, y));
        }
        while spots.len() < 3 {
            spots.push((W as f32 * 0.3, H as f32 * 0.3));
        }
        for (f, spot) in spots.iter().enumerate() {
            self.factions[f].cx = spot.0;
            self.factions[f].cy = spot.1;
            let cap_name = format!("{}城", self.place_stem());
            self.outposts[f].push(Outpost {
                x: spot.0,
                y: spot.1,
                name: cap_name,
                founded: 0.0,
                house_t: 0.0,
            });
            self.farm_plan[f].push(Vec::new());
            self.farm_quota[f].push(0);
            // 开局人少，而且散在聚落周围一圈，不是挤在一个点上
            for _ in 0..4 {
                if let Some((x, y)) = self.free_spot(spot.0, spot.1, 2.4, 8.5) {
                    self.spawn(f, x, y, Job::Villager);
                }
            }
            // 首领：等级 2，带名字
            if self.spawn(f, spot.0, spot.1, Job::Leader) {
                if let Some(i) = self.units.iter().rposition(|u| u.job == Job::Leader && !u.dead) {
                    let nm = self.rng.below(8);
                    self.units[i].level = 2;
                    self.units[i].maxhp = Unit::max_hp(2, false);
                    self.units[i].hp = self.units[i].maxhp;
                    self.units[i].hero_name = (f * 16 + nm) as u16;
                }
            }
            // 一名斥候 + 一名战士
            for job in [Job::Scout, Job::Warrior] {
                if let Some((x, y)) = self.free_spot(spot.0, spot.1, 2.2, 6.0) {
                    self.spawn(f, x, y, job);
                }
            }

            // 初始建筑不能压在水/岩上：出生点常常挨着海岸或山脚，
            // 旧版直接按固定偏移放，精灵首都的神龛有一局正好落在岩石里（wet_buildings=1）。
            // 这里先试原偏移，不行就绕一圈找最近的可通行空地。
            for (dx, dy, kind, hp) in [
                (1.0f32, 1.0f32, Kind::House, 120.0f32),
                (-2.0f32, 2.0f32, Kind::Shrine, 90.0f32),
            ] {
                let mut placed = false;
                'search: for r in 0..7i32 {
                    for a in 0..8 {
                        let (ox, oy) = if r == 0 {
                            (dx, dy)
                        } else {
                            let ang = a as f32 * 0.785;
                            (dx + ang.cos() * r as f32, dy + ang.sin() * r as f32)
                        };
                        let (x, y) = (spot.0 + ox, spot.1 + oy);
                        if !self.pass_at(x, y) {
                            continue;
                        }
                        if self
                            .buildings
                            .iter()
                            .any(|b| (b.x - x).hypot(b.y - y) < 2.2)
                        {
                            continue;
                        }
                        self.buildings.push(Building {
                            x,
                            y,
                            f: f as u8,
                            kind,
                            hp,
                            build: 1.0,
                            cool: 0.0,
                        });
                        placed = true;
                        break 'search;
                    }
                }
                if !placed {
                    // 实在找不到空地就退回聚落中心，至少不会泡在水里
                    self.buildings.push(Building {
                        x: spot.0,
                        y: spot.1,
                        f: f as u8,
                        kind,
                        hp,
                        build: 1.0,
                        cool: 0.0,
                    });
                }
            }
        }
        self.log(0, format!("三族各自立起第一座神龛。"));
    }

    /* ---------------- 单位 ---------------- */
}
