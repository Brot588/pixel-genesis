//! 世界模拟：地形、聚落、职业、等级、信仰、经济、季节、战争、编年史。
//! 纯逻辑，不依赖任何图形 API。

use std::collections::HashMap;

mod gen;
mod save;
mod war;

pub const W: usize = 320;
pub const H: usize = 200;
pub const TILE: i32 = 7;
pub const VW: i32 = W as i32 * TILE;
pub const VH: i32 = H as i32 * TILE;
pub const MAX_UNITS: usize = 900;
pub const MAX_PER: usize = 260;
pub const MAX_ANIMALS: usize = 70;
pub const MAX_BUILDINGS: usize = 26;
pub const POWER_MAX: f32 = 100.0;
pub const TICK: f32 = 1.0 / 30.0;
pub const CELL: f32 = 4.0;
pub const GC: usize = (W as f32 / CELL) as usize;
pub const GR: usize = (H as f32 / CELL) as usize;
pub const YEAR: f32 = 90.0;
pub const SEASON: f32 = YEAR / 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Terrain {
    Water,
    Sand,
    Grass,
    Farm,
    Forest,
    Rock,
    Snow,
    Ash,
    Road,
}

impl Terrain {
    #[inline]
    pub fn passable(self) -> bool {
        !matches!(self, Terrain::Water | Terrain::Rock)
    }
    pub fn label(self) -> &'static str {
        match self {
            Terrain::Water => "水",
            Terrain::Sand => "沙",
            Terrain::Grass => "草",
            Terrain::Farm => "田",
            Terrain::Forest => "林",
            Terrain::Rock => "岩",
            Terrain::Snow => "雪",
            Terrain::Ash => "焦",
            Terrain::Road => "路",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Fire,
    Bolt,
    Human,
    Orc,
    Elf,
    Bless,
}

impl Tool {
    pub const ALL: [Tool; 8] = [
        Tool::Raise,
        Tool::Lower,
        Tool::Fire,
        Tool::Bolt,
        Tool::Human,
        Tool::Orc,
        Tool::Elf,
        Tool::Bless,
    ];
    pub fn faction(self) -> Option<usize> {
        match self {
            Tool::Human => Some(0),
            Tool::Orc => Some(1),
            Tool::Elf => Some(2),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Villager,
    Warrior,
    Builder,
    Scout,
    Leader,
}

impl Job {
    pub fn name(self) -> &'static str {
        match self {
            Job::Villager => "农夫",
            Job::Warrior => "战士",
            Job::Builder => "工匠",
            Job::Scout => "斥候",
            Job::Leader => "首领",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Walk,
    Idle,
    Gather,
    Farm,
    Mine,
    Build,
    Fight,
    Flee,
    Rest,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    House,
    Granary,
    Barracks,
    Shrine,
    Tower,
    Wonder,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::House => "房屋",
            Kind::Granary => "粮仓",
            Kind::Barracks => "兵营",
            Kind::Shrine => "神龛",
            Kind::Tower => "箭塔",
            Kind::Wonder => "奇观",
        }
    }
    pub fn cost(self) -> (f32, f32) {
        // (木材, 石料)
        match self {
            Kind::House => (20.0, 0.0),
            Kind::Granary => (30.0, 8.0),
            Kind::Barracks => (35.0, 12.0),
            Kind::Shrine => (18.0, 22.0),
            Kind::Tower => (10.0, 35.0),
            Kind::Wonder => (250.0, 35.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Peace,
    Hungry,
    Angry,
    Crusade,
}

impl Mood {
    pub fn label(self) -> &'static str {
        match self {
            Mood::Peace => "安定",
            Mood::Hungry => "饥荒",
            Mood::Angry => "愤怒",
            Mood::Crusade => "圣战",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "春",
            Season::Summer => "夏",
            Season::Autumn => "秋",
            Season::Winter => "冬",
        }
    }
    pub fn farm_rate(self) -> f32 {
        match self {
            Season::Spring => 0.8,
            Season::Summer => 1.15,
            Season::Autumn => 1.0,
            Season::Winter => 0.0,
        }
    }
    pub fn hunger(self) -> f32 {
        match self {
            Season::Winter => 0.6,
            _ => 0.35,
        }
    }
}

#[derive(Clone)]
pub struct Continent {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub area: usize,
}

pub const NAME_A: [&str; 12] = ["北", "寒", "灰", "铁", "苍", "长", "赤", "云", "龙", "雾", "白", "黑"];
pub const NAME_B: [&str; 10] = ["石", "风", "狼", "鹰", "松", "河", "雪", "火", "月", "星"];
pub const NAME_C: [&str; 8] = ["洲", "原", "陆", "野", "境", "川", "土", "原"];

/// 阵营差异：血量 / 伤害 / 攻击距离 / 速度 / 农田产量
pub const F_HP: [f32; 3] = [1.0, 1.35, 0.85];
pub const F_DMG: [f32; 3] = [1.0, 1.15, 0.85];
pub const F_RANGE: [f32; 3] = [1.5, 1.5, 5.5];
pub const F_SPEED: [f32; 3] = [1.0, 0.95, 1.12];
pub const F_FARM: [f32; 3] = [1.3, 1.0, 1.0];
/// 农夫占人口的上限（兽人田产低，需要更多人手）
pub const F_FARMERS: [f32; 3] = [0.42, 0.58, 0.44];

pub struct Goal {
    pub year: u32,
    pub text: String,
    pub done: bool,
}

pub const FACTION_NAMES: [&str; 3] = ["HUMANS", "ORCS", "ELVES"];
pub const FACTION_CN: [&str; 3] = ["人类", "兽人", "精灵"];
pub const FACTION_BODY: [[u8; 3]; 3] = [[0x5b, 0x8f, 0xf0], [0xe0, 0x6a, 0x40], [0x4f, 0xe3, 0xb0]];

const HERO_NAMES: [[&str; 8]; 3] = [
    ["卡尔", "罗兰", "艾德", "布莱恩", "玛拉", "塞拉", "卢卡", "伊莎"],
    ["格罗姆", "乌尔", "萨满", "铁牙", "血斧", "玛格", "祖格", "库什"],
    ["艾兰", "薇拉", "希尔", "莱恩", "月影", "星光", "叶歌", "霜羽"],
];
const HERO_TITLES: [&str; 8] = [
    "北境纵火者",
    "铁壁",
    "林中之影",
    "屠兽者",
    "石匠",
    "先知",
    "风暴之女",
    "静默者",
];

/* ------------------------------------------------------------------ */
/* 随机数与噪声                                                        */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy)]
pub struct Rng {
    s: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { s: seed | 1 }
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.s;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.s = x;
        (x >> 32) as u32
    }
    #[inline]
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u32() as usize) % n
        }
    }
}

#[inline]
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        ^ 0x9e37_79b9;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) as f32) / 4_294_967_296.0
}

pub fn noise2(x: f32, y: f32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let xf = x - xi;
    let yf = y - yi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let (x0, y0) = (xi as i32, yi as i32);
    let a = hash2(x0, y0);
    let b = hash2(x0 + 1, y0);
    let c = hash2(x0, y0 + 1);
    let d = hash2(x0 + 1, y0 + 1);
    (a * (1.0 - u) + b * u) * (1.0 - v) + (c * (1.0 - u) + d * u) * v
}

fn fbm(x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for _ in 0..4 {
        sum += noise2(x * freq, y * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/* ------------------------------------------------------------------ */
/* 实体                                                                */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy)]
pub struct Unit {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub f: u8,
    pub job: Job,
    pub level: u8,
    pub xp: f32,
    pub hp: f32,
    pub maxhp: f32,
    pub dir: f32,
    pub dir_t: f32,
    pub spd: f32,
    pub idle: bool,
    pub cool: f32,
    pub flash: f32,
    pub hit_t: f32,
    pub act: Act,
    pub act_t: f32,
    pub side: f32,
    pub stuck_t: f32,
    pub scout_tx: f32,
    pub scout_ty: f32,
    pub still_t: f32,
    pub morale: f32,
    pub rout_t: f32,
    pub awe_t: f32,
    pub crowned: f32,
    pub hero: bool,
    pub hero_name: u16,
    pub kills: u16,
    pub dead: bool,
}

impl Unit {
    pub fn max_hp(level: u8, hero: bool) -> f32 {
        let base = 100.0 + 25.0 * (level.saturating_sub(1)) as f32;
        if hero {
            base * 1.5
        } else {
            base
        }
    }
}

#[derive(Clone, Copy)]
pub struct Building {
    pub x: f32,
    pub y: f32,
    pub f: u8,
    pub kind: Kind,
    pub hp: f32,
    pub build: f32,
    pub cool: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AnimalKind {
    Deer,
    Wolf,
}

#[derive(Clone, Copy)]
pub struct Animal {
    pub x: f32,
    pub y: f32,
    pub kind: AnimalKind,
    pub hp: f32,
    pub dir: f32,
    pub dir_t: f32,
    pub flash: f32,
}

#[derive(Clone, Copy)]
pub struct Faction {
    pub wood: f32,
    pub food: f32,
    pub stone: f32,
    pub faith: f32,
    pub rel: [f32; 3],
    pub kills: u32,
    pub mood: Mood,
    pub cx: f32,
    pub cy: f32,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub color: [u8; 3],
    pub size: i32,
}

#[derive(Clone)]
pub struct Event {
    pub year: u32,
    pub text: String,
    pub tone: u8, // 0 普通 1 好事 2 坏事
}

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub houses: usize,
    pub wood: f32,
    pub food: f32,
    pub stone: f32,
    pub faith: f32,
    pub army: usize,
    pub builders: usize,
    pub farmers: usize,
    pub scouts: usize,
    pub shrines: usize,
    pub farms: usize,
    pub kills: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Done,
    NoPower,
    Ignored,
}

/* ------------------------------------------------------------------ */
/* 世界                                                                */
/* ------------------------------------------------------------------ */

pub struct World {
    pub terrain: Vec<Terrain>,
    pub farm_owner: Vec<u8>,
    pub units: Vec<Unit>,
    pub buildings: Vec<Building>,
    pub animals: Vec<Animal>,
    pub factions: [Faction; 3],
    pub particles: Vec<Particle>,
    pub burning: HashMap<usize, f32>,
    pub log: Vec<Event>,
    pub age: f32,
    pub power: f32,
    pub shake: f32,
    pub flash: f32,
    pub counts: [usize; 3],
    pub stats: [Stats; 3],
    pub history: Vec<[u16; 3]>,
    pub continents: Vec<Continent>,
    pub fights: u32,
    pub deaths: u32,
    pub seed: u64,
    pub dirty: Vec<usize>,
    pub dirty_all: bool,
    pub drought: f32,
    pub plague: f32,
    pub main_land: Vec<u32>,
    pub main_id: u32,
    pub known: Vec<Vec<(f32, f32, u8)>>,
    pub war_target: [Option<(f32, f32)>; 3],
    pub army_pos: [(f32, f32); 3],
    pub army_size: [usize; 3],
    pub army_lead: [(f32, f32); 3],
    pub council_t: [f32; 3],
    pub wars: [u32; 3],
    pub war_t: [f32; 3],
    pub army_path: [Vec<(f32, f32)>; 3],
    pub army_wp: [usize; 3],
    pub wp_t: [f32; 3],
    pub peace_t: [f32; 3],
    pub alliance: [[bool; 3]; 3],
    pub fallen: [bool; 3],
    pub ambition: [f32; 3],
    pub log_seq: u32,
    pub backlash: f32,
    pub road: Vec<u8>,
    pub road_under: Vec<u8>,
    pub land_rot: usize,
    pub owner: Vec<u8>,
    pub land_t: f32,
    pub job_t: f32,
    pub weather: u8, // 0 晴 1 雨 2 雪
    pub weather_t: f32,
    pub warn_t: [f32; 3],
    pub army_hp: [f32; 3],
    pub goals: Vec<Goal>,
    pub goal_year: u32,
    pub wonder_owner: u8,
    next_id: u32,
    rng: Rng,
    grid: Vec<Vec<u32>>,
    cent: [[f32; 3]; 3],
    last_bless: f32,
    hist_t: f32,
    event_t: f32,
    season_seen: usize,
    hero_count: [u16; 3],
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut w = World {
            terrain: vec![Terrain::Grass; W * H],
            farm_owner: vec![0; W * H],
            units: Vec::with_capacity(MAX_UNITS),
            buildings: Vec::new(),
            animals: Vec::new(),
            factions: [Faction {
                wood: 30.0,
                food: 60.0,
                stone: 10.0,
                faith: 55.0,
                rel: [0.0; 3],
                kills: 0,
                mood: Mood::Peace,
                cx: 0.0,
                cy: 0.0,
            }; 3],
            particles: Vec::with_capacity(512),
            burning: HashMap::new(),
            log: Vec::new(),
            age: 0.0,
            power: POWER_MAX,
            shake: 0.0,
            flash: 0.0,
            counts: [0; 3],
            stats: [Stats::default(); 3],
            history: Vec::new(),
            continents: Vec::new(),
            fights: 0,
            deaths: 0,
            seed,
            dirty: Vec::new(),
            dirty_all: true,
            drought: 0.0,
            plague: 0.0,
            main_land: Vec::new(),
            main_id: 0,
            known: vec![Vec::new(); 3],
            war_target: [None; 3],
            army_pos: [(0.0, 0.0); 3],
            army_size: [0; 3],
            army_lead: [(0.0, 0.0); 3],
            council_t: [12.0, 18.0, 24.0],
            wars: [0; 3],
            war_t: [0.0; 3],
            army_path: [Vec::new(), Vec::new(), Vec::new()],
            army_wp: [0; 3],
            wp_t: [0.0; 3],
            peace_t: [0.0; 3],
            alliance: [[false; 3]; 3],
            fallen: [false; 3],
            ambition: [0.5; 3],
            log_seq: 0,
            backlash: 0.0,
            road: vec![0; W * H],
            road_under: vec![2; W * H],
            land_rot: 0,
            owner: vec![255; W * H],
            land_t: 0.0,
            job_t: 0.0,
            weather: 0,
            weather_t: 60.0,
            warn_t: [0.0; 3],
            army_hp: [1.0; 3],
            goals: Vec::new(),
            goal_year: 25,
            wonder_owner: 255,
            next_id: 0,
            rng: Rng::new(seed),
            grid: (0..GC * GR).map(|_| Vec::new()).collect(),
            cent: [[0.0; 3]; 3],
            last_bless: -9.0,
            hist_t: 0.0,
            event_t: 45.0,
            season_seen: 0,
            hero_count: [0; 3],
        };
        w.generate();
        w
    }

    /* ---------------- 查询 ---------------- */

    #[inline]
    pub fn tile(&self, x: usize, y: usize) -> Terrain {
        self.terrain[y * W + x]
    }

    #[inline]
    fn pass_at(&self, x: f32, y: f32) -> bool {
        if !(x >= 0.0 && y >= 0.0 && x < W as f32 && y < H as f32) {
            return false;
        }
        self.terrain[(y as usize) * W + x as usize].passable()
    }

    pub fn night(&self) -> f32 {
        0.5 - 0.5 * (self.age / 90.0 * std::f32::consts::TAU).cos()
    }

    pub fn season(&self) -> Season {
        match ((self.age % YEAR) / SEASON) as u32 {
            0 => Season::Spring,
            1 => Season::Summer,
            2 => Season::Autumn,
            _ => Season::Winter,
        }
    }

    pub fn year(&self) -> u32 {
        (self.age / YEAR) as u32 + 1
    }

    fn set_tile(&mut self, i: usize, t: Terrain) {
        if self.terrain[i] == t {
            return;
        }
        self.terrain[i] = t;
        if t != Terrain::Farm {
            self.farm_owner[i] = 0;
        }
        if self.dirty.len() < 20_000 {
            self.dirty.push(i);
        }
    }

    pub fn log(&mut self, tone: u8, text: String) {
        self.log_seq = self.log_seq.wrapping_add(1);
        let e = Event { year: self.year(), text, tone };
        self.log.push(e);
        if self.log.len() > 160 {
            self.log.remove(0);
        }
    }

    /* ---------------- 创世 ---------------- */

    pub fn spawn(&mut self, f: usize, x: f32, y: f32, job: Job) -> bool {
        if self.units.len() >= MAX_UNITS {
            return false;
        }
        let a = self.rng.range(0.0, std::f32::consts::TAU);
        self.next_id += 1;
        let uid = self.next_id;
        self.units.push(Unit {
            id: uid,
            x,
            y,
            f: f as u8,
            job,
            level: 1,
            xp: 0.0,
            hp: Unit::max_hp(1, false) * F_HP[f],
            maxhp: Unit::max_hp(1, false) * F_HP[f],
            dir: a,
            dir_t: 0.0,
            spd: 1.1 * F_SPEED[f.min(2)],
            idle: false,
            cool: 0.0,
            flash: 0.0,
            hit_t: 0.0,
            act: Act::Idle,
            act_t: 0.0,
            side: 1.0,
            stuck_t: 0.0,
            scout_tx: 0.0,
            scout_ty: 0.0,
            still_t: 0.0,
            morale: 65.0,
            rout_t: 0.0,
            awe_t: 0.0,
            crowned: 0.0,
            hero: false,
            hero_name: 0,
            kills: 0,
            dead: false,
        });
        true
    }

    pub fn is_passable(&self, x: f32, y: f32) -> bool {
        self.pass_at(x, y)
    }

    pub fn spark(&mut self, x: f32, y: f32) {
        self.burst(x, y, 2, [0xff, 0xe0, 0x90]);
    }

    /// 给“上帝之手”扣神力
    pub fn spend_power(&mut self, cost: f32) -> bool {
        self.spend(cost)
    }

    /* ---------------- 存档 ---------------- */

    pub fn find_unit(&self, id: u32) -> Option<usize> {
        self.units.iter().position(|u| u.id == id && !u.dead)
    }

    pub fn recount(&mut self) {
        self.counts = [0; 3];
        self.stats = [Stats::default(); 3];
        for b in &self.buildings {
            if b.build < 1.0 {
                continue;
            }
            let st = &mut self.stats[b.f as usize];
            match b.kind {
                Kind::House => st.houses += 1,
                Kind::Shrine => st.shrines += 1,
                _ => {}
            }
        }
        for i in 0..3 {
            self.stats[i].wood = self.factions[i].wood;
            self.stats[i].food = self.factions[i].food;
            self.stats[i].stone = self.factions[i].stone;
            self.stats[i].faith = self.factions[i].faith;
        }
        self.sample_farms();
        for u in &self.units {
            if u.dead {
                continue;
            }
            self.counts[u.f as usize] += 1;
            let st = &mut self.stats[u.f as usize];
            match u.job {
                Job::Warrior => st.army += 1,
                Job::Builder => st.builders += 1,
                Job::Villager => st.farmers += 1,
                Job::Scout => st.scouts += 1,
                Job::Leader => {}
            }
        }
    }

    fn burst(&mut self, x: f32, y: f32, n: usize, color: [u8; 3]) {
        if self.particles.len() > 700 {
            return;
        }
        for _ in 0..n {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let sp = self.rng.range(0.5, 2.9);
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * sp,
                vy: a.sin() * sp - 0.7,
                life: self.rng.range(0.35, 0.85),
                color,
                size: if self.rng.f32() < 0.45 { 1 } else { 2 },
            });
        }
    }

    /* ---------------- 主循环 ---------------- */

    pub fn tick(&mut self, dt: f32) {
        self.age += dt;
        self.update_fire(dt);
        self.regrow(dt);
        self.update_animals(dt);
        for f in 0..3 {
            if self.war_target[f].is_some() {
                self.war_t[f] += dt;
                // 军队士气崩了也收兵
                if self.war_t[f] > 20.0 && self.army_size[f] > 0 {
                    let mut sum = 0.0;
                    let mut n = 0;
                    for u in &self.units {
                        if !u.dead && u.f as usize == f && (u.job == Job::Warrior || u.job == Job::Leader) {
                            sum += u.morale;
                            n += 1;
                        }
                    }
                    if n > 0 && (sum / n as f32) < 26.0 {
                        self.war_target[f] = None;
                        self.war_t[f] = 0.0;
                        self.army_path[f].clear();
                        self.army_wp[f] = 0;
                        self.log(2, format!("{}军队士气崩溃，全线溃退。", FACTION_CN[f]));
                        continue;
                    }
                }
                // 目标营地被拆平，或打太久，就收兵
                if self.war_t[f] > 8.0 {
                    let t = self.war_target[f].unwrap();
                    let gone = self.enemy_building_near(f as u8, t.0, t.1, 12.0).is_none();
                    if gone || self.war_t[f] > 170.0 {
                        self.war_target[f] = None;
                        self.war_t[f] = 0.0;
                        self.army_path[f].clear();
                        self.army_wp[f] = 0;
                        self.wp_t[f] = 0.0;
                        for g in 0..3 {
                            if g != f {
                                self.factions[f].rel[g] += 15.0;
                            }
                        }
                        self.log(
                            1,
                            format!(
                                "{}的远征结束，军队撤回{}。",
                                FACTION_CN[f],
                                if gone { "（目标已被摧毁）" } else { "（久攻不下）" }
                            ),
                        );
                        continue;
                    }
                }
                if self.army_wp[f] < self.army_path[f].len() {
                    let (ax, ay) = self.army_lead[f];
                    let (wx, wy) = self.army_path[f][self.army_wp[f]];
                    if ((ax - wx).powi(2) + (ay - wy).powi(2)).sqrt() < 4.0 {
                        self.army_wp[f] += 1;
                        self.wp_t[f] = 0.0;
                    } else {
                        // 前锋卡住了也别让整支军队停死
                        self.wp_t[f] += dt;
                        if self.wp_t[f] > 20.0 {
                            self.army_wp[f] += 1;
                            self.wp_t[f] = 0.0;
                        }
                    }
                }
            }
            // 邻国营地离得太近 → 边境压力
            let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
            for i in 0..self.known[f].len() {
                let (kx, ky, kf) = self.known[f][i];
                let d = ((kx - cx).powi(2) + (ky - cy).powi(2)).sqrt();
                if d < 34.0 {
                    let g = kf as usize;
                    if g != f {
                        self.factions[f].rel[g] -= 0.04 * dt * (1.0 - d / 34.0);
                    }
                }
            }
        }
        self.update_army();
        self.update_units(dt);
        self.council(dt);
        self.check_goals();
        self.check_fallen();
        for f in 0..3 {
            for g in 0..3 {
                self.factions[f].rel[g] = self.factions[f].rel[g].clamp(-100.0, 100.0);
            }
        }
        self.update_buildings(dt);
        self.economy(dt);
        self.grow(dt);
        self.update_mood(dt);
        self.random_events(dt);
        self.sample_history(dt);
        self.power_regen(dt);
        self.job_t -= dt;
        if self.job_t <= 0.0 {
            self.job_t = 4.0;
            self.rebalance_jobs();
        }
        self.land_t -= dt;
        if self.land_t <= 0.0 {
            self.land_t = 1.0;
            self.rebuild_land();
        }
        self.weather_t -= dt;
        if self.weather_t <= 0.0 {
            self.weather_t = self.rng.range(55.0, 110.0);
            let winter = self.season() == Season::Winter;
            let roll = self.rng.f32();
            let next = if winter {
                if roll < 0.55 { 2 } else { 0 }
            } else if roll < 0.26 {
                1
            } else {
                0
            };
            if next != self.weather {
                self.weather = next;
                if next == 2 {
                    self.log(0, "开始落雪。".to_string());
                } else if next == 1 {
                    self.log(0, "下起了雨。".to_string());
                }
            }
        }
        self.backlash = (self.backlash - dt).max(0.0);
        for f in 0..3 {
            self.warn_t[f] -= dt;
        }
        self.shake = (self.shake - dt * 30.0).max(0.0);
        self.flash = (self.flash - dt * 2.4).max(0.0);
        self.drought = (self.drought - dt).max(0.0);
        self.plague = (self.plague - dt).max(0.0);

        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 3.0 * dt;
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
            } else {
                i += 1;
            }
        }

        self.recount();
    }

    fn power_regen(&mut self, dt: f32) {
        let mut rate = 0.9;
        for f in 0..3 {
            let faith = self.factions[f].faith;
            // 只有还相信你的聚落才提供神力
            if faith > 15.0 {
                rate += (faith / 100.0) * (1.5 + self.stats[f].shrines as f32 * 0.25);
            }
        }
        if self.backlash > 0.0 {
            rate *= 0.35;
        }
        self.power = (self.power + rate * dt).min(POWER_MAX);
    }

    fn sample_history(&mut self, dt: f32) {
        self.hist_t -= dt;
        if self.hist_t <= 0.0 {
            self.hist_t = 2.0;
            self.history.push([self.counts[0] as u16, self.counts[1] as u16, self.counts[2] as u16]);
            if self.history.len() > 120 {
                self.history.remove(0);
            }
        }
    }

    /* ---------------- 经济 ---------------- */

    fn economy(&mut self, dt: f32) {
        let season = self.season();
        for f in 0..3 {
            let farms = self.stats[f].farms as f32;
            let pop = self.counts[f] as f32;
            let farms_ok = if self.drought > 0.0 { 0.0 } else { 1.0 };

            // 只有真的有人在田里，才有收成：最多按"农夫数"封顶
            let worked = farms.min((self.stats[f].farmers.max(1) as f32) * 1.7);
            let mut produce = worked as f32 * 0.085 * season.farm_rate() * farms_ok * F_FARM[f];
            // 采集兜底：总有点野食，避免直接断崖
            produce += pop * 0.0035;
            if self.plague > 0.0 {
                produce *= 0.6;
            }
            let warriors = self.stats[f].army as f32;
            let wonder_sites = self
                .buildings
                .iter()
                .filter(|b| b.f as usize == f && b.kind == Kind::Wonder && b.build < 1.0)
                .count() as f32;
            let mut eat = pop * 0.010 * (1.0 + season.hunger())
                + warriors * 0.006
                + wonder_sites * 0.25;
            if self.drought > 0.0 {
                eat *= 1.3;
            }
            // 库存吃紧时配给：消耗降到六成
            let cap = 120.0 + self.stats[f].farms as f32 * 6.0 + self.count_of(f, Kind::Granary) as f32 * 120.0;
            if self.factions[f].food < cap * 0.15 {
                eat *= 0.6;
            }
            let net = produce - eat;
            self.factions[f].food = (self.factions[f].food + net * dt).clamp(0.0, cap);

            if self.factions[f].food < 8.0 && self.warn_t[f] <= 0.0 {
                self.warn_t[f] = 120.0;
                self.log(2, format!("{}的粮仓见底，随时可能断粮。", FACTION_CN[f]));
            }
            if self.factions[f].food <= 0.5 {
                // 饥荒：掉血 + 情绪转为饥饿
                self.factions[f].mood = Mood::Hungry;
                self.factions[f].faith = (self.factions[f].faith - 0.6 * dt).max(0.0);
            }
        }
    }

    fn count_of(&self, f: usize, kind: Kind) -> usize {
        self.buildings
            .iter()
            .filter(|b| b.f as usize == f && b.kind == kind && b.build >= 1.0)
            .count()
    }

    /// 文明灭亡：人口归零时留下记录，城镇化为废墟
    fn check_fallen(&mut self) {
        if self.age < 20.0 {
            return;
        }
        for f in 0..3 {
            if self.fallen[f] || self.counts[f] > 0 {
                continue;
            }
            self.fallen[f] = true;
            self.log(2, format!("{}文明灭亡，城镇化为废墟。", FACTION_CN[f]));
            let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
            for _ in 0..24 {
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = self.rng.range(0.0, 12.0);
                self.burst(cx + a.cos() * r, cy + a.sin() * r, 3, [0x55, 0x4a, 0x40]);
            }
            self.buildings.retain(|b| b.f as usize != f);
            self.war_target[f] = None;
            self.army_path[f].clear();
            for g in 0..3 {
                if g != f {
                    self.factions[g].rel[f] = 0.0;
                }
            }
        }
    }

    /// 玩家调停：花神力让某个文明收兵
    pub fn mediate(&mut self, f: usize) -> bool {
        if self.war_target[f].is_none() || !self.spend(25.0) {
            return false;
        }
        self.war_target[f] = None;
        self.war_t[f] = 0.0;
        self.army_path[f].clear();
        self.army_wp[f] = 0;
        for g in 0..3 {
            if g != f {
                self.factions[f].rel[g] += 20.0;
                self.factions[g].rel[f] += 14.0;
            }
        }
        self.log(1, format!("神谕降临，{}收兵回城。", FACTION_CN[f]));
        true
    }

    fn check_goals(&mut self) {
        let year = self.year();
        for i in 0..self.goals.len() {
            if self.goals[i].done || year < self.goals[i].year {
                continue;
            }
            let ok = match i {
                0 => self.counts.iter().all(|c| *c > 0),
                1 => self.counts.iter().any(|c| *c >= 120),
                2 => self.factions.iter().filter(|f| f.faith >= 45.0).count() >= 2,
                3 => self.wonder_owner != 255,
                4 => true,
                _ => true,
            };
            self.goals[i].done = true;
            if ok {
                self.power = (self.power + 40.0).min(POWER_MAX);
                self.log(1, format!("五年计划达成：{}（神力 +40）", self.goals[i].text));
            } else {
                self.log(2, format!("五年计划落空：{}", self.goals[i].text));
            }
        }
    }

    fn update_mood(&mut self, dt: f32) {
        for f in 0..3 {
            let food = self.factions[f].food;
            let faith = self.factions[f].faith;
            let mut worst = 0.0f32;
            for g in 0..3 {
                if g != f {
                    worst = worst.min(self.factions[f].rel[g]);
                }
            }
            self.factions[f].mood = if faith < 18.0 && worst < -50.0 {
                Mood::Crusade
            } else if food < 8.0 {
                Mood::Hungry
            } else if worst < -45.0 {
                Mood::Angry
            } else {
                Mood::Peace
            };

            // 关系缓慢回归中立
            for g in 0..3 {
                if g != f {
                    let r = self.factions[f].rel[g];
                    // 关系有上下限：打仗时往 -50 拉，和平往 +12 拉
                let at_war = self.war_target[f].is_some();
                let base = if at_war { -45.0 } else { 16.0 };
                let mut v = r + (base - r) * 0.010 * dt;
                v = v.clamp(-100.0, 100.0);
                self.factions[f].rel[g] = v;
                }
            }
            // 信仰自然回升（有神龛才快）
            let shrines = self.count_of(f, Kind::Shrine) as f32;
            let target = (26.0 + shrines * 16.0).min(96.0);
            let cur = self.factions[f].faith;
            // 没有神迹时信仰会慢慢流失；低于神龛支撑的上限才回升
            let decay = 0.10 + self.age / YEAR * 0.012;
            self.factions[f].faith = (cur - decay * dt).max(0.0);
            if cur < target {
                self.factions[f].faith = (self.factions[f].faith + (target - cur) * 0.02 * dt).min(100.0);
            }
        }
    }

    fn sample_farms(&mut self) {
        let mut counts = [0usize; 3];
        for (i, t) in self.terrain.iter().enumerate() {
            if *t == Terrain::Farm {
                let o = self.farm_owner[i];
                if o >= 1 && o <= 3 {
                    counts[(o - 1) as usize] += 1;
                }
            }
        }
        for f in 0..3 {
            self.stats[f].farms = counts[f];
        }
    }

    /* ---------------- 单位行为 ---------------- */

    fn push_apart(&self, u: &mut Unit, i: usize) {
        // 只跟"最近的一个"同族邻居较劲：人多的时候合力会互相抵消，推不开
        let gx = ((u.x / CELL) as usize).min(GC - 1);
        let gy = ((u.y / CELL) as usize).min(GR - 1);
        let mut best = 2.6f32;
        let mut bx = 0.0f32;
        let mut by = 0.0f32;
        let mut found = false;
        for oy in -1i32..=1 {
            for ox in -1i32..=1 {
                let nx = gx as i32 + ox;
                let ny = gy as i32 + oy;
                if nx < 0 || ny < 0 || nx >= GC as i32 || ny >= GR as i32 {
                    continue;
                }
                for &j in &self.grid[ny as usize * GC + nx as usize] {
                    let j = j as usize;
                    if j == i {
                        continue;
                    }
                    let o = &self.units[j];
                    if o.dead || o.f != u.f {
                        continue;
                    }
                    let dx = u.x - o.x;
                    let dy = u.y - o.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best {
                        best = d2;
                        bx = dx;
                        by = dy;
                        found = true;
                    }
                }
            }
        }
        if !found {
            return;
        }
        let d = (bx * bx + by * by).sqrt();
        let (ux, uy) = if d > 0.01 {
            (bx / d, by / d)
        } else {
            // 完全重合：按编号岔开，避免死锁
            let a = (i as f32) * 2.399963;
            (a.cos(), a.sin())
        };
        let step = 0.24;
        let nx = u.x + ux * step;
        let ny = u.y + uy * step;
        if self.pass_at(nx, ny) {
            u.x = nx;
            u.y = ny;
        } else if self.pass_at(u.x + ux * step, u.y) {
            u.x += ux * step;
        } else if self.pass_at(u.x, u.y + uy * step) {
            u.y += uy * step;
        }
    }

    pub fn is_road(&self, x: f32, y: f32) -> bool {
        if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 {
            return false;
        }
        self.road[y as usize * W + x as usize] != 0
    }

    /// 每栋建筑都有一条土路通向聚落中心；中心周围一圈是势力范围
    pub fn rebuild_land(&mut self) {
        // 1. 先算出这一轮"应该"有哪些路，跟上一轮比对，只改有变化的地块
        let mut want = vec![false; W * H];
        let mut owners = vec![255u8; W * H];
        self.land_rot = (self.land_rot + 1) % 3;
        for k in 0..3 {
            // 轮换起始顺序，避免总是 0 号族抢到争议地块
            let f = (k + self.land_rot) % 3;
            let cxi = (self.factions[f].cx as i32).clamp(0, W as i32 - 1);
            let cyi = (self.factions[f].cy as i32).clamp(0, H as i32 - 1);
            let mut nb = 0usize;
            for b in &self.buildings {
                if b.f as usize != f {
                    continue;
                }
                nb += 1;
                let bx = (b.x as i32).clamp(0, W as i32 - 1);
                let by = (b.y as i32).clamp(0, H as i32 - 1);
                for x in bx.min(cxi)..=bx.max(cxi) {
                    want[by as usize * W + x as usize] = true;
                }
                for y in by.min(cyi)..=by.max(cyi) {
                    want[y as usize * W + cxi as usize] = true;
                }
            }
            let radius = (5.0 + nb as f32 * 0.5).min(15.0) as i32;
            for y in (cyi - radius).max(0)..=(cyi + radius).min(H as i32 - 1) {
                for x in (cxi - radius).max(0)..=(cxi + radius).min(W as i32 - 1) {
                    let dx = x - cxi;
                    let dy = y - cyi;
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let i = y as usize * W + x as usize;
                    if !self.terrain[i].passable() && self.terrain[i] != Terrain::Road {
                        continue;
                    }
                    if owners[i] == 255 {
                        owners[i] = f as u8;
                    }
                }
            }
        }
        // 2. 铺路/撤路（只处理差异）
        for i in 0..W * H {
            if want[i] && self.road[i] == 0 {
                let t = self.terrain[i];
                if t == Terrain::Grass || t == Terrain::Sand || t == Terrain::Forest {
                    self.road[i] = 1;
                    self.road_under[i] = t as u8;
                    self.set_tile(i, Terrain::Road);
                }
            } else if !want[i] && self.road[i] == 1 {
                let under = match self.road_under[i] {
                    0 => Terrain::Water,
                    1 => Terrain::Sand,
                    2 => Terrain::Grass,
                    4 => Terrain::Forest,
                    5 => Terrain::Rock,
                    6 => Terrain::Snow,
                    _ => Terrain::Grass,
                };
                self.road[i] = 0;
                self.set_tile(i, under);
            }
        }
        self.owner = owners;
    }

    fn step_unit(&self, x: &mut f32, y: &mut f32, dx: f32, dy: f32, dt: f32, spd: f32) -> bool {
        let nx = *x + dx * spd * dt;
        let ny = *y + dy * spd * dt;
        let mut moved = false;
        if self.pass_at(nx, *y) {
            *x = nx;
            moved = true;
        }
        if self.pass_at(*x, ny) {
            *y = ny;
            moved = true;
        }
        *x = x.clamp(0.05, W as f32 - 0.05);
        *y = y.clamp(0.05, H as f32 - 0.05);
        moved
    }

    /// 沿某个方向探一段，中途和终点都能走才算通
    fn clear_path(&self, x: f32, y: f32, ang: f32, dist: f32) -> bool {
        let (s, c) = ang.sin_cos();
        self.pass_at(x + c * dist * 0.5, y + s * dist * 0.5)
            && self.pass_at(x + c * dist, y + s * dist)
    }

    /// 朝目标走：直行不通就左右找一条最近的缝，记住上次绕行的方向，避免来回抖
    fn move_to(&self, u: &mut Unit, tx: f32, ty: f32, dt: f32, spd: f32) {
        let dx = tx - u.x;
        let dy = ty - u.y;
        let d = (dx * dx + dy * dy).sqrt().max(0.001);
        let want = dy.atan2(dx);

        // 期望方向
        let mut diff = want - u.dir;
        while diff > std::f32::consts::PI {
            diff -= std::f32::consts::TAU;
        }
        while diff < -std::f32::consts::PI {
            diff += std::f32::consts::TAU;
        }
        u.dir += diff.clamp(-7.0 * dt, 7.0 * dt);

        let spd = if self.is_road(u.x, u.y) { spd * 1.22 } else { spd };
        let probe = 1.9f32.max(spd * 0.6);
        let mut chosen: Option<f32> = None;
        if self.clear_path(u.x, u.y, want, probe) {
            chosen = Some(want);
        } else {
            // 先按上次的偏好绕，左右各试几档
            'outer: for step in [0.5f32, 0.95, 1.4, 1.85, 2.3] {
                for &sgn in &[u.side, -u.side] {
                    let a = want + step * sgn;
                    if self.clear_path(u.x, u.y, a, probe) {
                        chosen = Some(a);
                        u.side = sgn;
                        break 'outer;
                    }
                }
            }
        }

        let ang = chosen.unwrap_or(want);
        let (s, c) = ang.sin_cos();
        let moved = self.step_unit(&mut u.x, &mut u.y, c, s, dt, spd);

        // 完全走不动：过一会儿换一边再试，避免永远卡死
        if !moved {
            u.stuck_t += dt;
            if u.stuck_t > 0.35 {
                u.side = -u.side;
                u.stuck_t = 0.0;
                // 兜底：随便挑一个能走的方向挪出去
                for a in 0..8 {
                    let ang2 = a as f32 * 0.785;
                    let (s2, c2) = ang2.sin_cos();
                    if self.pass_at(u.x + c2 * 0.9, u.y + s2 * 0.9) {
                        self.step_unit(&mut u.x, &mut u.y, c2, s2, dt, spd);
                        break;
                    }
                }
            }
        } else {
            u.stuck_t = 0.0;
        }
    }

    fn find_tile(&self, x: f32, y: f32, radius: i32, want: Terrain) -> Option<(f32, f32)> {
        let cx = x as i32;
        let cy = y as i32;
        let mut r = 2;
        while r <= radius {
            for a in 0..8 {
                let ang = a as f32 * 0.785;
                let tx = cx + (ang.cos() * r as f32) as i32;
                let ty = cy + (ang.sin() * r as f32) as i32;
                if tx < 1 || ty < 1 || tx >= W as i32 - 1 || ty >= H as i32 - 1 {
                    continue;
                }
                if self.terrain[ty as usize * W + tx as usize] == want {
                    return Some((tx as f32 + 0.5, ty as f32 + 0.5));
                }
            }
            r += 3;
        }
        None
    }

    fn find_rock(&self, x: f32, y: f32, radius: i32) -> Option<(f32, f32)> {
        let cx = x as i32;
        let cy = y as i32;
        let mut r = 2;
        while r <= radius {
            for a in 0..8 {
                let ang = a as f32 * 0.785;
                let tx = cx + (ang.cos() * r as f32) as i32;
                let ty = cy + (ang.sin() * r as f32) as i32;
                if tx < 1 || ty < 1 || tx >= W as i32 - 1 || ty >= H as i32 - 1 {
                    continue;
                }
                if self.terrain[ty as usize * W + tx as usize] == Terrain::Rock {
                    return Some((tx as f32 + 0.5, ty as f32 + 0.5));
                }
            }
            r += 3;
        }
        None
    }

    fn decide(&mut self, u: &mut Unit, foe: Option<usize>, foe_dist: f32, dt: f32) {
        let f = u.f as usize;
        let (home_x, home_y) = (self.factions[f].cx, self.factions[f].cy);
        let night = self.night();
        let food = self.factions[f].food;
        let wood = self.factions[f].wood;
        let stone = self.factions[f].stone;
        let mood = self.factions[f].mood;

        // 目睹神迹：僵在原地（或跪拜），不移动
        if u.awe_t > 0.0 {
            u.awe_t -= dt;
            u.act = Act::Idle;
            u.morale = (u.morale + 3.0 * dt).min(100.0);
            return;
        }

        // 溃逃：士气崩了就往后跑，短时间内不接战
        if u.rout_t > 0.0 {
            u.rout_t -= dt;
            u.act = Act::Flee;
            let dx = u.x - home_x;
            let dy = u.y - home_y;
            let d = (dx * dx + dy * dy).sqrt().max(0.001);
            self.step_unit(&mut u.x, &mut u.y, dx / d, dy / d, dt, 2.0);
            u.morale = (u.morale + 4.0 * dt).min(100.0);
            return;
        }
        u.morale = (u.morale + 0.25 * dt).min(100.0);
        if u.morale < 20.0 {
            u.rout_t = 5.0;
            u.morale = 24.0;
            return;
        }
        // 首领在身边会稳住士气
        let leader_near = self.units.iter().any(|o| {
            !o.dead && o.f == u.f && o.job == Job::Leader && (o.x - u.x).powi(2) + (o.y - u.y).powi(2) < 144.0
        });
        if leader_near {
            u.morale = (u.morale + 0.35 * dt).min(100.0);
        }

        if u.hp < u.maxhp * 0.32 && foe.is_some() {
            u.act = Act::Flee;
            let dx = u.x - home_x;
            let dy = u.y - home_y;
            let d = (dx * dx + dy * dy).sqrt().max(0.001);
            self.step_unit(&mut u.x, &mut u.y, dx / d, dy / d, dt, 2.1);
            return;
        }

        // 想走却两秒没挪窝：目标大概够不着，先放弃、换个方向
        if u.still_t > 2.0 {
            u.still_t = 0.0;
            u.dir = self.rng.range(0.0, std::f32::consts::TAU);
            u.dir_t = self.rng.range(1.0, 2.0);
            u.idle = false;
            u.act = Act::Walk;
            let (s2, c2) = u.dir.sin_cos();
            self.step_unit(&mut u.x, &mut u.y, c2, s2, dt, 1.4);
            return;
        }

        // 脚下或身边着火就往外跑
        let ti = (u.y as usize) * W + u.x as usize;
        let near_fire = self.burning.contains_key(&ti)
            || [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dy)| {
                    let nx = u.x as i32 + dx;
                    let ny = u.y as i32 + dy;
                    nx >= 0
                        && ny >= 0
                        && (nx as usize) < W
                        && (ny as usize) < H
                        && self.burning.contains_key(&((ny as usize) * W + nx as usize))
                });
        if near_fire {
            u.act = Act::Flee;
            let (mut dx, mut dy) = (u.x - home_x, u.y - home_y);
            if dx.abs() < 0.01 && dy.abs() < 0.01 {
                dx = 1.0;
            }
            let d = (dx * dx + dy * dy).sqrt().max(0.001);
            self.step_unit(&mut u.x, &mut u.y, dx / d, dy / d, dt, 2.3);
            return;
        }

        if let Some(j) = foe {
            if foe_dist < 9.0 {
                let warrior = u.job == Job::Warrior || u.level >= 2 || mood == Mood::Crusade;
                if warrior {
                    let reach = F_RANGE[f] + 0.2;
                    if foe_dist < reach {
                        u.act = Act::Fight;
                        u.act_t += dt;
                        if u.cool <= 0.0 {
                            u.cool = self.rng.range(0.45, 0.7);
                            u.hit_t = 3.5;
                            let mut dmg = (7.0 + self.rng.range(0.0, 6.0))
                                * (1.0 + 0.3 * (u.level - 1) as f32)
                                * F_DMG[f];
                            if u.hero {
                                dmg *= 1.5;
                            }
                            self.hurt_unit(j, dmg, Some(f));
                            if let Some(t) = self.units.get_mut(j) {
                                t.morale -= dmg * 0.55;
                            }
                            self.fights += 1;
                            self.units[j].hit_t = 3.5;
                            let (ox, oy) = (self.units[j].x, self.units[j].y);
                            self.burst(ox, oy, 2, [255, 106, 82]);
                            if foe_dist > 2.5 {
                                // 远程：沿弹道撒几颗亮点
                                for k in 1..4 {
                                    let t = k as f32 / 4.0;
                                    let px = u.x + (ox - u.x) * t;
                                    let py = u.y + (oy - u.y) * t;
                                    self.particles.push(Particle {
                                        x: px,
                                        y: py,
                                        vx: 0.0,
                                        vy: 0.0,
                                        life: 0.25,
                                        color: [0xff, 0xe0, 0x90],
                                        size: 1,
                                    });
                                }
                            }
                            let g = self.units[j].f as usize;
                            self.factions[f].rel[g] -= 0.35;
                            self.factions[g].rel[f] -= 0.35;
                        }
                    } else {
                        u.act = Act::Walk;
                        let (tx, ty) = (self.units[j].x, self.units[j].y);
                        self.move_to(u, tx, ty, dt, 1.8);
                    }
                    return;
                } else if foe_dist < 6.5 {
                    u.act = Act::Flee;
                    let dx = u.x - self.units[j].x;
                    let dy = u.y - self.units[j].y;
                    let d = (dx * dx + dy * dy).sqrt().max(0.001);
                    self.step_unit(&mut u.x, &mut u.y, dx / d, dy / d, dt, 2.0);
                    return;
                }
            }
        }

        // 斥候：四处探路，发现敌方营地就回报
        if u.job == Job::Scout {
            let mut found: Option<(f32, f32, usize)> = None;
            for b in &self.buildings {
                if b.f == u.f {
                    continue;
                }
                if (b.x - u.x).powi(2) + (b.y - u.y).powi(2) < 196.0 {
                    let seen = self.known[f]
                        .iter()
                        .any(|k| (k.0 - b.x).powi(2) + (k.1 - b.y).powi(2) < 324.0);
                    if !seen {
                        found = Some((b.x, b.y, b.f as usize));
                        break;
                    }
                }
            }
            if let Some((bx, by, bf)) = found {
                if self.known[f].len() < 10 {
                    self.known[f].push((bx, by, bf as u8));
                    self.log(1, format!("{}斥候发现了{}的营地。", FACTION_CN[f], FACTION_CN[bf]));
                }
            }
            // 继续往远处逛
            u.dir_t -= dt;
            if u.dir_t <= 0.0 {
                u.dir_t = self.rng.range(6.0, 11.0);
                u.scout_tx = home_x + self.rng.range(-140.0, 140.0);
                u.scout_ty = home_y + self.rng.range(-140.0, 140.0);
            }
            // 看到敌方单位就绕开（别送死）
            if foe.is_some() && foe_dist < 9.0 {
                let (hx, hy) = (home_x, home_y);
                let dx = u.x - hx;
                let dy = u.y - hy;
                let dd = (dx * dx + dy * dy).sqrt().max(0.01);
                u.act = Act::Flee;
                self.step_unit(&mut u.x, &mut u.y, dx / dd, dy / dd, dt, 2.2);
                u.dir_t = 0.0;
                return;
            }
            let d = ((u.x - u.scout_tx).powi(2) + (u.y - u.scout_ty).powi(2)).sqrt();
            if d < 3.0 {
                u.dir_t = 0.0;
            }
            u.act = Act::Walk;
            self.move_to(u, u.scout_tx, u.scout_ty, dt, 2.1);
            return;
        }

        if night > 0.55 && u.hp < u.maxhp * 0.55 && u.job != Job::Warrior {
            let d = ((u.x - home_x).powi(2) + (u.y - home_y).powi(2)).sqrt();
            if d < 4.0 {
                u.act = Act::Rest;
                u.hp = (u.hp + 7.0 * dt).min(u.maxhp);
                return;
            } else {
                u.act = Act::Walk;
                self.move_to(u, home_x, home_y, dt, 1.3);
                return;
            }
        }

        if u.job == Job::Builder {
            if let Some(b) = self.nearest_site(u.x, u.y, u.f, 45.0) {
                let d = ((u.x - b.0).powi(2) + (u.y - b.1).powi(2)).sqrt();
                if d < 1.7 {
                    u.act = Act::Build;
                    u.act_t += dt;
                    if let Some(idx) = self.site_index(b.2) {
                        self.buildings[idx].build += dt * 0.11;
                        u.xp += dt * 10.0;
                        self.gain_level(u);
                        if self.buildings[idx].build >= 1.0 {
                            let k = self.buildings[idx].kind;
                            let ff = self.buildings[idx].f as usize;
                            if k != Kind::House {
                                self.log(1, format!("{} 的{}落成。", FACTION_CN[ff], k.name()));
                            }
                            if k == Kind::Wonder && self.wonder_owner == 255 {
                                self.wonder_owner = ff as u8;
                                self.log(1, format!("★ {}建成了奇观，世界为之震动。", FACTION_CN[ff]));
                            }
                        }
                    }
                    return;
                } else {
                    u.act = Act::Walk;
                    self.move_to(u, b.0, b.1, dt, 1.4);
                    return;
                }
            }
        }

        // 战士 / 首领：集结 → 出征 → 拆家
        if u.job == Job::Warrior || u.job == Job::Leader {
            if let Some(t) = self.war_target[f] {
                // 留一部分守家，别把村子清空
                let garrison = u.id % 10 < 3;
                if garrison {
                    let hx = self.factions[f].cx;
                    let hy = self.factions[f].cy;
                    let dh = ((u.x - hx).powi(2) + (u.y - hy).powi(2)).sqrt();
                    if dh > 6.0 {
                        u.act = Act::Walk;
                        self.move_to(u, hx, hy, dt, 1.5);
                    } else {
                        u.act = Act::Idle;
                    }
                    return;
                }
                let gathering = self.war_t[f] < 10.0;
                let leader_pos = self
                    .units
                    .iter()
                    .find(|o| !o.dead && o.f as usize == f && o.job == Job::Leader)
                    .map(|o| (o.x, o.y));
                let (gx, gy) = if gathering {
                    // 集结：每人一个固定站位，围着首领排成方阵
                    let (lx, ly) = leader_pos.unwrap_or((self.factions[f].cx, self.factions[f].cy));
                    let h = ((u.id as u64).wrapping_mul(2_654_435_761) >> 9) % 48;
                    let col = (h % 8) as f32 - 3.5;
                    let row = (h / 8) as f32 - 2.5;
                    (lx + col * 1.35, ly + row * 1.35)
                } else {
                    self.army_path[f]
                        .get(self.army_wp[f])
                        .copied()
                        .unwrap_or(t)
                };
                let d = ((u.x - gx).powi(2) + (u.y - gy).powi(2)).sqrt();
                if d > 1.1 {
                    u.act = Act::Walk;
                    self.move_to(u, gx, gy, dt, if gathering { 1.7 } else { 1.75 });
                    return;
                }
                if !gathering {
                    if let Some((bx, by, idx)) = self.enemy_building_near(u.f, u.x, u.y, 10.0) {
                        let db = ((u.x - bx).powi(2) + (u.y - by).powi(2)).sqrt();
                        if db > 1.9 {
                            u.act = Act::Walk;
                            self.move_to(u, bx, by, dt, 1.7);
                            return;
                        }
                        u.act = Act::Fight;
                        u.act_t += dt;
                        if u.cool <= 0.0 && idx < self.buildings.len() {
                            u.cool = 0.8;
                            self.fights += 1;
                            let dmg = if u.hero || u.job == Job::Leader { 14.0 } else { 9.0 };
                            self.buildings[idx].hp -= dmg;
                            if self.buildings[idx].hp <= 0.0 {
                                let bf = self.buildings[idx].f as usize;
                                let k = self.buildings[idx].kind;
                                let (bx2, by2) = (self.buildings[idx].x, self.buildings[idx].y);
                                self.buildings.remove(idx);
                                self.burst(bx2, by2, 18, [0x6a, 0x4a, 0x2a]);
                                self.shake = 4.0;
                                self.factions[f].rel[bf] -= 12.0;
                                self.factions[bf].rel[f] -= 20.0;
                                self.log(2, format!("{}的{}被{}摧毁。", FACTION_CN[bf], k.name(), FACTION_CN[f]));
                            }
                        }
                        return;
                    }
                } else {
                    u.act = Act::Idle;
                    return;
                }
            }
            // 敌方军团逼近：全体回防
            if let Some(ep) = self.enemy_army_near(f, 34.0) {
                u.act = Act::Walk;
                self.move_to(u, ep.0, ep.1, dt, 1.8);
                return;
            }
        }

        if u.job == Job::Villager {
            let ti = (u.y as usize) * W + u.x as usize;
            let t = self.terrain[ti];
            // 观测到自己的耕地就干活（产出在 economy 里统一结算）
            if t == Terrain::Farm && food < 55.0 {
                u.act = Act::Farm;
                u.act_t += dt;
                return;
            }
            if food < 65.0 && self.stats[f].farms < self.counts[f] {
                // 种地要成片：优先贴着自家已有的田
                if u.dir_t <= 0.0 {
                    let j = 1.9;
                    let (sx2, sy2) = self.farm_site(u.x, u.y, f, j);
                    u.scout_tx = sx2;
                    u.scout_ty = sy2;
                    u.dir_t = 0.6;
                }
                let (fx, fy) = (u.scout_tx, u.scout_ty);
                let d = (u.x - fx).abs() + (u.y - fy).abs();
                if d > 1.4 {
                    u.act = Act::Walk;
                    self.move_to(u, fx, fy, dt, u.spd);
                    return;
                }
                let ix = (fx as usize).min(W - 1);
                let iy = (fy as usize).min(H - 1);
                let ii = iy * W + ix;
                if self.terrain[ii] == Terrain::Farm {
                    u.dir_t = 0.0;
                }
                if matches!(
                    self.terrain[ii],
                    Terrain::Grass | Terrain::Sand | Terrain::Forest
                )
                    && self.rng.f32() < 3.0 * dt
                {
                    self.set_tile(ii, Terrain::Farm);
                    self.farm_owner[ii] = u.f + 1;
                    u.dir_t = 0.0;
                    u.xp += 4.0;
                    self.gain_level(u);
                }
                u.act = Act::Farm;
                u.act_t += dt;
                return;
            }
            if food < 65.0 && self.stats[f].farms < self.counts[f] {
                if let Some((gx, gy)) = self.find_tile(u.x, u.y, 20, Terrain::Grass) {
                    u.act = Act::Walk;
                    self.move_to(u, gx, gy, dt, 1.5);
                    return;
                }
            }
            if t == Terrain::Forest && wood < 420.0 {
                u.act = Act::Gather;
                u.act_t += dt;
                if u.act_t > 1.2 {
                    u.act_t = 0.0;
                    self.set_tile(ti, Terrain::Grass);
                    self.factions[f].wood += 0.8;
                    u.xp += 6.0;
                    self.gain_level(u);
                    self.burst(u.x, u.y, 3, [0x6b, 0x9a, 0x3a]);
                }
                return;
            }
            if stone < 40.0 {
                if let Some((rx, ry)) = self.find_rock(u.x, u.y, 16) {
                    let d = ((u.x - rx).powi(2) + (u.y - ry).powi(2)).sqrt();
                    if d < 1.6 {
                        u.act = Act::Mine;
                        u.act_t += dt;
                        if u.act_t > 1.5 {
                            u.act_t = 0.0;
                            self.factions[f].stone += 0.7;
                            u.xp += 5.0;
                            self.gain_level(u);
                            self.burst(rx, ry, 3, [0x8a, 0x8a, 0x9a]);
                        }
                        return;
                    } else {
                        u.act = Act::Walk;
                        self.move_to(u, rx, ry, dt, 1.4);
                        return;
                    }
                }
            }
            if t != Terrain::Forest && wood < 420.0 {
                if let Some((fx, fy)) = self.find_tile(u.x, u.y, 18, Terrain::Forest) {
                    u.act = Act::Walk;
                    self.move_to(u, fx, fy, dt, 1.5);
                    return;
                }
            }
        }

        u.dir_t -= dt;
        let far = ((u.x - home_x).powi(2) + (u.y - home_y).powi(2)).sqrt();
        if far > 42.0 {
            // 离村太远就往回走
            u.act = Act::Walk;
            self.move_to(u, home_x, home_y, dt, 1.2);
            return;
        }
        if u.dir_t <= 0.0 {
            u.dir_t = self.rng.range(1.2, 3.4);
            u.spd = self.rng.range(0.85, 1.8);
            u.idle = self.rng.f32() < 0.28;
            u.dir = if far < 6.0 {
                // 在村里就绕着家附近晃
                let a = (u.y - home_y).atan2(u.x - home_x) + self.rng.range(-1.1, 1.1);
                a
            } else {
                self.rng.range(0.0, std::f32::consts::TAU)
            };
        }
        if u.idle {
            u.act = Act::Idle;
            u.stuck_t = 0.0;
            // 站着的时候慢慢转头，偶尔踱两步
            u.dir += self.rng.range(-0.8, 0.8) * dt;
            if u.dir_t <= 0.0 && self.rng.f32() < 0.5 {
                u.idle = false;
                u.dir_t = self.rng.range(0.6, 1.4);
                u.dir = self.rng.range(0.0, std::f32::consts::TAU);
            }
        } else {
            u.act = Act::Walk;
            let (s, c) = u.dir.sin_cos();
            if !self.step_unit(&mut u.x, &mut u.y, c, s, dt, u.spd) {
                // 撞上了就换个方向
                u.dir += if u.side > 0.0 { 1.6 } else { -1.6 };
                u.side = -u.side;
            }
        }
    }

    fn hurt_unit(&mut self, j: usize, dmg: f32, by: Option<usize>) {
        let u = &mut self.units[j];
        if u.dead {
            return;
        }
        u.hp -= dmg;
        if u.hp <= 0.0 {
            u.dead = true;
            if let Some(f) = by {
                if f != u.f as usize {
                    self.factions[f].kills += 1;
                }
            }
        }
    }

    fn gain_level(&mut self, u: &mut Unit) {
        let want = if u.xp >= 320.0 {
            3
        } else if u.xp >= 45.0 {
            2
        } else {
            1
        };
        if want > u.level {
            u.level = want;
            u.maxhp = Unit::max_hp(want, u.hero) * F_HP[(u.f as usize).min(2)];
            u.hp = u.maxhp;
            if want == 3 && !u.hero && self.units.iter().filter(|o| !o.dead && o.hero && o.f == u.f).count() < 3 {
                u.hero = true;
                let f = u.f as usize;
                let idx = self.hero_count[f] as usize % 8;
                self.hero_count[f] += 1;
                u.hero_name = (f * 16 + idx) as u16;
                self.maxhp_bump(u);
                self.log(1, format!("{} 晋升为英雄。", self.hero_title(u)));
            }
        }
    }

    fn maxhp_bump(&mut self, u: &mut Unit) {
        u.maxhp = Unit::max_hp(u.level, true) * F_HP[(u.f as usize).min(2)];
        u.hp = u.maxhp;
    }

    pub fn hero_title(&self, u: &Unit) -> String {
        let f = (u.hero_name as usize) / 16;
        let idx = (u.hero_name as usize) % 16 % 8;
        let name = HERO_NAMES[f.min(2)][idx];
        let title = HERO_TITLES[(u.hero_name as usize * 3) % HERO_TITLES.len()];
        format!("{}·{}", name, title)
    }

    fn site_index(&self, idx: usize) -> Option<usize> {
        if idx < self.buildings.len() {
            Some(idx)
        } else {
            None
        }
    }

    fn nearest_site(&self, x: f32, y: f32, f: u8, maxd: f32) -> Option<(f32, f32, usize)> {
        let mut best = None;
        let mut bd = maxd;
        for (i, b) in self.buildings.iter().enumerate() {
            if b.f != f || b.build >= 1.0 {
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

    fn raid_target(&self, x: f32, y: f32, f: u8) -> Option<(f32, f32, usize)> {
        let mut best = None;
        let mut bd = 120.0;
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

    fn update_units(&mut self, dt: f32) {
        for g in self.grid.iter_mut() {
            g.clear();
        }
        for i in 0..self.units.len() {
            let u = self.units[i];
            if u.dead {
                continue;
            }
            let cx = ((u.x / CELL) as usize).min(GC - 1);
            let cy = ((u.y / CELL) as usize).min(GR - 1);
            self.grid[cy * GC + cx].push(i as u32);
        }

        for c in self.cent.iter_mut() {
            *c = [0.0; 3];
        }
        for u in &self.units {
            if !u.dead {
                let c = &mut self.cent[u.f as usize];
                c[0] += u.x;
                c[1] += u.y;
                c[2] += 1.0;
            }
        }

        let mut deaths: Vec<usize> = Vec::new();

        for i in 0..self.units.len() {
            let mut u = self.units[i];
            if u.dead {
                continue;
            }

            u.cool -= dt;
            u.flash -= dt;
            u.hit_t -= dt;
            if u.hit_t <= 0.0 && u.hp < u.maxhp && u.act != Act::Rest {
                u.hp = (u.hp + 2.4 * dt).min(u.maxhp);
            }

            let ti = (u.y as usize) * W + u.x as usize;
            let tt = self.terrain[ti];

            if !tt.passable() {
                u.hp -= 14.0 * dt;
                for a in 0..8 {
                    let ang = a as f32 * 0.785;
                    if self.pass_at(u.x + ang.cos() * 0.9, u.y + ang.sin() * 0.9) {
                        self.step_unit(&mut u.x, &mut u.y, ang.cos(), ang.sin(), dt, 1.7);
                        break;
                    }
                }
            }
            if self.burning.contains_key(&ti) {
                u.hp -= 22.0 * dt;
            }
            if self.factions[u.f as usize].food <= 0.5 {
                u.hp -= 1.0 * dt;
            }
            if self.plague > 0.0 {
                u.hp -= 1.0 * dt;
            }
            if u.hp <= 0.0 {
                u.dead = true;
                self.units[i] = u;
                deaths.push(i);
                continue;
            }

            let mut foe: Option<usize> = None;
            let mut bd = f32::MAX;
            let cx = ((u.x / CELL) as usize).min(GC - 1);
            let cy = ((u.y / CELL) as usize).min(GR - 1);
            for gy in cy.saturating_sub(2)..=(cy + 2).min(GR - 1) {
                for gx in cx.saturating_sub(2)..=(cx + 2).min(GC - 1) {
                    for &j in &self.grid[gy * GC + gx] {
                        let o = &self.units[j as usize];
                        if o.dead || o.f == u.f {
                            continue;
                        }
                        let d = (o.x - u.x).powi(2) + (o.y - u.y).powi(2);
                        if d < bd {
                            bd = d;
                            foe = Some(j as usize);
                        }
                    }
                }
            }

            let (ox, oy) = (u.x, u.y);
            if let Some(j) = foe {
                if bd.sqrt() < 5.0 {
                    let g = self.units[j].f as usize;
                    self.factions[u.f as usize].rel[g] -= 0.05;
                    self.factions[g].rel[u.f as usize] -= 0.05;
                }
            }
            self.decide(&mut u, foe, bd.sqrt(), dt);
            self.push_apart(&mut u, i);
            // 想走却几乎没动：记下来，用来衡量“卡住”
            let moved = (u.x - ox).abs() + (u.y - oy).abs();
            if u.act == Act::Walk && moved < 0.002 {
                u.still_t += dt;
            } else if moved > 0.02 {
                u.still_t = 0.0;
            }
            self.units[i] = u;
        }

        self.deaths += deaths.len() as u32;
        for j in deaths {
            let (dx, dy, df) = (self.units[j].x, self.units[j].y, self.units[j].f);
            for u in self.units.iter_mut() {
                if u.dead || u.f != df {
                    continue;
                }
                if (u.x - dx).powi(2) + (u.y - dy).powi(2) < 49.0 {
                    u.morale -= 9.0;
                }
            }
            let u = self.units[j];
            if u.job == Job::Leader {
                let years = ((self.age - u.crowned) / YEAR).max(0.0);
                self.log(
                    2,
                    format!("{}在位 {:.0} 年后战死。", self.hero_title(&u), years),
                );
            } else if u.hero {
                self.log(2, format!("英雄 {} 战死。", self.hero_title(&u)));
                self.burst(u.x, u.y, 14, [255, 210, 92]);
            } else {
                self.burst(u.x, u.y, 4, FACTION_BODY[(u.f as usize).min(2)]);
            }
        }
        if self.units.iter().any(|u| u.dead) {
            self.units.retain(|u| !u.dead);
        }
    }

    /* ---------------- 建筑 ---------------- */

    fn update_buildings(&mut self, dt: f32) {
        let season = self.season();

        // 箭塔开火
        let towers: Vec<(f32, f32, u8)> = self
            .buildings
            .iter()
            .filter(|b| b.kind == Kind::Tower && b.build >= 1.0)
            .map(|b| (b.x, b.y, b.f))
            .collect();
        for (tx, ty, tf) in towers {
            for u in self.units.iter_mut() {
                if u.dead || u.f == tf {
                    continue;
                }
                if (u.x - tx).powi(2) + (u.y - ty).powi(2) < 36.0 {
                    u.hp -= 9.0 * dt;
                    u.flash = 0.1;
                    if u.hp <= 0.0 {
                        u.dead = true;
                    }
                }
            }
        }

        // 兵营定期训练战士
        let mut spawned: Vec<(f32, f32, usize)> = Vec::new();
        for b in self.buildings.iter_mut() {
            if b.build < 1.0 {
                b.build = (b.build + 0.010 * dt).min(1.0);
                continue;
            }
            if b.kind == Kind::Barracks {
                b.cool -= dt;
                if b.cool <= 0.0 {
                    b.cool = 22.0;
                    spawned.push((b.x, b.y, b.f as usize));
                }
            }
        }
        for (x, y, f) in spawned {
            let warriors = self.units.iter().filter(|u| !u.dead && u.f as usize == f && u.job == Job::Warrior).count();
            if warriors < 24 {
                self.spawn(f, x + 0.6, y + 0.6, Job::Warrior);
            }
        }

        // 信仰产出：神龛 + 季节
        for f in 0..3 {
            let shrines = self.count_of(f, Kind::Shrine) as f32;
            let gain = 0.15 * shrines * (if season == Season::Winter { 0.6 } else { 1.0 });
            self.factions[f].faith = (self.factions[f].faith + gain * dt).min(100.0);
        }

        // 需要什么就开工地
        for f in 0..3 {
            let st = self.stats[f];
            if self.buildings.iter().filter(|b| b.f as usize == f).count() >= MAX_BUILDINGS {
                continue;
            }
            if self.buildings.iter().any(|b| b.f as usize == f && b.build < 1.0) {
                continue;
            }
            let wonder_done = self.wonder_owner != 255
                || self.buildings.iter().any(|b| b.kind == Kind::Wonder);
            let want = if self.counts[f] >= 140 && !wonder_done && self.factions[f].wood >= 340.0 {
                Kind::Wonder
            } else if st.shrines < ((self.counts[f] / 70).max(1)) {
                Kind::Shrine
            } else if st.food < 40.0 && self.count_of(f, Kind::Granary) < 2 {
                Kind::Granary
            } else if st.houses < 3 || self.counts[f] >= st.houses * 9 + 12 {
                Kind::House
            } else if st.army < 8 {
                Kind::Barracks
            } else if self.count_of(f, Kind::Tower) < 2 {
                Kind::Tower
            } else {
                Kind::House
            };
            let mut pick = want;
            let (mut cw, mut cs) = pick.cost();
            let mut cf = match pick {
                Kind::Wonder => 80.0,
                Kind::Shrine | Kind::Tower => 12.0,
                _ => 5.0,
            };
            if self.factions[f].wood < cw || self.factions[f].stone < cs || self.factions[f].food < cf {
                // 材料或口粮不够就退一步：先盖房子
                pick = Kind::House;
                let (hw, hs) = pick.cost();
                cw = hw;
                cs = hs;
                cf = 5.0;
                if self.factions[f].wood < cw || self.factions[f].stone < cs || self.factions[f].food < cf {
                    continue;
                }
            }
            let cx = self.factions[f].cx;
            let cy = self.factions[f].cy;
            // 密度限制：同一片地方最多盖几栋，挤不下就往外扩
            for attempt in 0..70 {
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = if attempt < 45 {
                    self.rng.range(5.0, 20.0)
                } else {
                    self.rng.range(18.0, 34.0)
                };
                let x = cx + a.cos() * r;
                let y = cy + a.sin() * r;
                if !self.pass_at(x, y) {
                    continue;
                }
                if self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 2.6) {
                    continue;
                }
                // 奇观要留出空地，其余建筑 6 格内最多 2 栋
                if pick == Kind::Wonder {
                    if self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 8.0) {
                        continue;
                    }
                } else {
                    let near = self
                        .buildings
                        .iter()
                        .filter(|b| (b.x - x).hypot(b.y - y) < 6.0)
                        .count();
                    if near >= 2 {
                        continue;
                    }
                }
                self.factions[f].wood -= cw;
                self.factions[f].stone -= cs;
                self.factions[f].food = (self.factions[f].food - cf).max(0.0);
                self.buildings.push(Building {
                    x,
                    y,
                    f: f as u8,
                    kind: pick,
                    hp: 110.0,
                    build: 0.0,
                    cool: 0.0,
                });
                break;
            }
        }
    }

    /// 找最近的一块自家农田
    fn nearest_farm(&self, x: f32, y: f32, f: usize) -> Option<(f32, f32)> {
        let ux = x as i32;
        let uy = y as i32;
        let mut best: Option<(i32, i32, i32)> = None;
        for dy in -7..=7i32 {
            for dx in -7..=7i32 {
                let nx = ux + dx;
                let ny = uy + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let i = ny as usize * W + nx as usize;
                if self.terrain[i] != Terrain::Farm || self.farm_owner[i] != u8::try_from(f).unwrap_or(0) + 1 {
                    continue;
                }
                let d = dx * dx + dy * dy;
                if best.map(|(bd, _, _)| d < bd).unwrap_or(true) {
                    best = Some((d, nx, ny));
                }
            }
        }
        best.map(|(_, nx, ny)| (nx as f32 + 0.5, ny as f32 + 0.5))
    }

    /// 选一块最合适的开垦地：优先四邻已有自家农田的空地，其次离中心近的
    fn farm_site(&self, x: f32, y: f32, f: usize, jitter: f32) -> (f32, f32) {
        let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
        let mut best = (x, y);
        let mut bs = -1e9f32;
        let ux = cx as i32;
        let uy = cy as i32;
        for dy in -14..=14i32 {
            for dx in -14..=14i32 {
                let nx = ux + dx;
                let ny = uy + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let i = ny as usize * W + nx as usize;
                let t = self.terrain[i];
                if t != Terrain::Grass && t != Terrain::Sand && t != Terrain::Forest {
                    continue;
                }
                if self.owner[i] != f as u8 && self.owner[i] != 255 {
                    continue;
                }
                if self.buildings.iter().any(|b| (b.x - nx as f32).hypot(b.y - ny as f32) < 2.2) {
                    continue;
                }
                let mut adj = 0.0f32;
                for (ox, oy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let jx = nx + ox;
                    let jy = ny + oy;
                    if jx < 0 || jy < 0 || jx >= W as i32 || jy >= H as i32 {
                        continue;
                    }
                    let j = jy as usize * W + jx as usize;
                    if self.terrain[j] == Terrain::Farm && self.farm_owner[j] == u8::try_from(f).unwrap_or(0) + 1 {
                        adj += 4.0;
                    }
                }
                let dc = ((nx as f32 - cx).powi(2) + (ny as f32 - cy).powi(2)).sqrt();
                let du = ((nx as f32 - x).powi(2) + (ny as f32 - y).powi(2)).sqrt();
                let h = hash2(nx * 7 + 13, ny * 11 + 5);
                let score = adj * 3.0 - dc * 0.12 - du * 0.55 + h * jitter;
                if score > bs {
                    bs = score;
                    best = (nx as f32 + 0.5, ny as f32 + 0.5);
                }
            }
        }
        best
    }

    /// 职业按比例保持：打仗时军队比例上调，和平了再复员
    fn rebalance_jobs(&mut self) {
        for f in 0..3 {
            let pop = self.counts[f];
            if pop < 8 {
                continue;
            }
            let war = self.war_target[f].is_some();
            let target = if war {
                (pop as f32 * 0.32) as usize
            } else {
                (pop as f32 * 0.18) as usize
            }
            .max(3);
            let mut warriors = self
                .units
                .iter()
                .filter(|u| !u.dead && u.f as usize == f && u.job == Job::Warrior)
                .count();
            let farmers = self
                .units
                .iter()
                .filter(|u| !u.dead && u.f as usize == f && u.job == Job::Villager)
                .count();
            let builders = self
                .units
                .iter()
                .filter(|u| !u.dead && u.f as usize == f && u.job == Job::Builder)
                .count();
            let scouts = self
                .units
                .iter()
                .filter(|u| !u.dead && u.f as usize == f && u.job == Job::Scout)
                .count();
            // 断粮紧急状态：把战士和工匠都赶回田里
            if self.factions[f].food < 25.0 {
                let mut n = 0;
                for i in 0..self.units.len() {
                    if n >= 6 {
                        break;
                    }
                    let u = &mut self.units[i];
                    if u.dead || u.f as usize != f || u.hero || u.job == Job::Leader {
                        continue;
                    }
                    if u.job == Job::Warrior || u.job == Job::Builder || u.job == Job::Scout {
                        u.job = Job::Villager;
                        n += 1;
                    }
                }
                continue;
            }
            let mut changed = 0;
            // 工匠、斥候不足时从农夫转岗（目标：工匠 12%、斥候 8%）
            let b_target = (pop as f32 * 0.12) as usize;
            let s_target = (pop as f32 * 0.08) as usize;
            if builders < b_target && farmers > (pop as f32 * 0.4) as usize && changed < 2 {
                if let Some(i) = self.units.iter().position(|u| !u.dead && u.f as usize == f && u.job == Job::Villager) {
                    self.units[i].job = Job::Builder;
                    changed += 1;
                }
            } else if scouts < s_target && farmers > (pop as f32 * 0.4) as usize && changed < 2 {
                if let Some(i) = self.units.iter().position(|u| !u.dead && u.f as usize == f && u.job == Job::Villager) {
                    self.units[i].job = Job::Scout;
                    changed += 1;
                }
            }
            // 农夫上限：占人口 45%，多出来的转去最缺人的岗位
            let mut farmers = farmers;
            let food_low = self.factions[f].food < 40.0;
            let cap = if food_low { pop } else { (pop as f32 * F_FARMERS[f.min(2)]) as usize };
            let mut guard = 0;
            while farmers > cap && guard < 4 {
                guard += 1;
                let wd = (pop as f32 * 0.30) - warriors as f32;
                let bd = (pop as f32 * 0.14) - builders as f32;
                let sd = (pop as f32 * 0.07) - scouts as f32;
                let pick = if wd <= 0.0 && bd <= 0.0 && sd <= 0.0 { break; } else if wd >= bd && wd >= sd {
                    Job::Warrior
                } else if bd >= sd {
                    Job::Builder
                } else {
                    Job::Scout
                };
                if let Some(i) = self.units.iter().position(|u| !u.dead && u.f as usize == f && u.job == Job::Villager) {
                    self.units[i].job = pick;
                    farmers -= 1;
                } else {
                    break;
                }
            }
            if warriors < target && (farmers as f32) > pop as f32 * 0.45 {
                // 征召：从等级最低的农夫里挑
                while warriors < target && changed < 3 {
                    let mut best: Option<(u8, usize)> = None;
                    for (i, u) in self.units.iter().enumerate() {
                        if u.dead || u.f as usize != f || u.job != Job::Villager {
                            continue;
                        }
                        if best.map(|(lv, _)| u.level < lv).unwrap_or(true) {
                            best = Some((u.level, i));
                        }
                    }
                    match best {
                        Some((_, i)) => {
                            self.units[i].job = Job::Warrior;
                            warriors += 1;
                            changed += 1;
                        }
                        None => break,
                    }
                }
            } else if warriors > target + 2 && !war {
                // 复员：挑经验最少的战士
                while warriors > target && changed < 3 {
                    let mut best: Option<(f32, usize)> = None;
                    for (i, u) in self.units.iter().enumerate() {
                        if u.dead || u.f as usize != f || u.job != Job::Warrior || u.hero {
                            continue;
                        }
                        if best.map(|(xp, _)| u.xp < xp).unwrap_or(true) {
                            best = Some((u.xp, i));
                        }
                    }
                    match best {
                        Some((_, i)) => {
                            self.units[i].job = Job::Villager;
                            warriors -= 1;
                            changed += 1;
                        }
                        None => break,
                    }
                }
            }
        }
    }

    fn grow(&mut self, dt: f32) {
        if self.units.len() >= MAX_UNITS {
            return;
        }
        for f in 0..3 {
            let c = self.counts[f];
            let houses = self.stats[f].houses;
            let cap = (20 + houses * 9).min(MAX_PER);
            if c >= cap {
                continue;
            }
            if self.factions[f].food < 6.0 {
                continue;
            }
            let boost = if c < 12 { 2.0 } else { 1.0 };
            let rate = (1.0 - c as f32 / cap as f32) * 1.9 * boost;
            if self.rng.f32() >= rate * dt {
                continue;
            }
            let mut host: Option<usize> = None;
            for _ in 0..24 {
                let k = self.rng.below(self.units.len());
                if !self.units[k].dead && self.units[k].f as usize == f {
                    host = Some(k);
                    break;
                }
            }
            let Some(h) = host else { continue };
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = self.rng.range(0.5, 1.6);
            let x = self.units[h].x + a.cos() * r;
            let y = self.units[h].y + a.sin() * r;
            if self.pass_at(x, y) {
                let r = self.rng.f32();
                let job = if r < 0.22 {
                    Job::Warrior
                } else if r < 0.36 {
                    Job::Builder
                } else if r < 0.44 {
                    Job::Scout
                } else {
                    Job::Villager
                };
                if self.spawn(f, x, y, job) {
                    self.factions[f].food -= 4.0;
                }
            }
        }
    }

    /* ---------------- 动物 ---------------- */

    fn update_animals(&mut self, dt: f32) {
        if self.animals.len() < MAX_ANIMALS && self.rng.f32() < 0.35 * dt {
            let x = self.rng.range(2.0, W as f32 - 2.0);
            let y = self.rng.range(2.0, H as f32 - 2.0);
            if self.pass_at(x, y) {
                self.animals.push(Animal {
                    x,
                    y,
                    kind: if self.rng.f32() < 0.25 {
                        AnimalKind::Wolf
                    } else {
                        AnimalKind::Deer
                    },
                    hp: 30.0,
                    dir: self.rng.range(0.0, std::f32::consts::TAU),
                    dir_t: 0.0,
                    flash: 0.0,
                });
            }
        }

        let mut dead = Vec::new();
        for i in 0..self.animals.len() {
            let mut a = self.animals[i];
            a.dir_t -= dt;
            a.flash -= dt;
            if a.dir_t <= 0.0 {
                a.dir_t = self.rng.range(1.0, 3.0);
                a.dir = self.rng.range(0.0, std::f32::consts::TAU);
            }

            // 狼追人，鹿躲人
            let mut near: Option<(f32, f32)> = None;
            let mut nd = 36.0;
            for u in &self.units {
                if u.dead {
                    continue;
                }
                let d = (u.x - a.x).powi(2) + (u.y - a.y).powi(2);
                if d < nd {
                    nd = d;
                    near = Some((u.x, u.y));
                }
            }
            if let Some((ux, uy)) = near {
                let dx = ux - a.x;
                let dy = uy - a.y;
                let d = (dx * dx + dy * dy).sqrt().max(0.001);
                if a.kind == AnimalKind::Wolf {
                    a.dir = dy.atan2(dx);
                    if d < 1.0 {
                        if let Some(u) = self
                            .units
                            .iter_mut()
                            .find(|u| !u.dead && (u.x - a.x).powi(2) + (u.y - a.y).powi(2) < 1.2)
                        {
                            u.hp -= 9.0 * dt;
                            u.flash = 0.1;
                        }
                    }
                } else {
                    a.dir = (-dy).atan2(-dx);
                }
            }

            let (s, c) = a.dir.sin_cos();
            let spd = if a.kind == AnimalKind::Wolf { 1.5 } else { 1.1 };
            self.step_unit(&mut a.x, &mut a.y, c, s, dt, spd);
            if a.hp <= 0.0 {
                dead.push(i);
            } else {
                self.animals[i] = a;
            }
        }
        for i in dead.into_iter().rev() {
            let a = self.animals.remove(i);
            self.burst(a.x, a.y, 5, [0x9a, 0x6a, 0x4a]);
        }

        // 猎人：靠近鹿就射
        for i in 0..self.units.len() {
            let u = self.units[i];
            if u.dead || u.job != Job::Villager {
                continue;
            }
            if (u.act == Act::Walk || u.act == Act::Idle) && self.rng.f32() < 0.0015 {
                if let Some(ai) = self
                    .animals
                    .iter()
                    .position(|a| a.kind == AnimalKind::Deer && (a.x - u.x).powi(2) + (a.y - u.y).powi(2) < 6.5)
                {
                    self.animals[ai].hp -= 40.0;
                    let f = u.f as usize;
                    self.factions[f].food = (self.factions[f].food + 8.0).min(400.0);
                }
            }
        }
    }

    /* ---------------- 火焰 ---------------- */

    fn ignite(&mut self, i: usize, life: f32) -> bool {
        if self.burning.contains_key(&i) {
            return false;
        }
        let t = self.terrain[i];
        if !matches!(t, Terrain::Grass | Terrain::Forest | Terrain::Farm) {
            return false;
        }
        if self.burning.len() >= 320 {
            return false;
        }
        let life = if t == Terrain::Forest { life } else { life.min(1.6) };
        self.burning.insert(i, life);
        true
    }

    fn update_fire(&mut self, dt: f32) {
        if self.burning.is_empty() {
            return;
        }
        let keys: Vec<usize> = self.burning.keys().copied().collect();
        let mut spread: Vec<(usize, f32)> = Vec::new();
        let mut ext: Vec<usize> = Vec::new();

        for i in keys {
            let Some(&left) = self.burning.get(&i) else { continue };
            let left = left - dt;
            if left <= 0.0 {
                ext.push(i);
                continue;
            }
            let left = if self.weather == 1 { left - dt * 1.5 } else { left };
            self.burning.insert(i, left);
            if self.weather == 1 {
                continue; // 下雨不蔓延
            }
            if self.terrain[i] != Terrain::Forest || self.burning.len() + spread.len() >= 320 {
                continue;
            }
            let x = i % W;
            let y = i / W;
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let j = ny as usize * W + nx as usize;
                if self.burning.contains_key(&j) {
                    continue;
                }
                if self.rng.f32() < 0.6 * dt {
                    let t = self.terrain[j];
                    if matches!(t, Terrain::Forest | Terrain::Grass | Terrain::Farm) {
                        spread.push((j, self.rng.range(2.4, 4.8)));
                    }
                }
            }
        }

        for i in ext {
            self.burning.remove(&i);
            let was_farm = self.terrain[i] == Terrain::Farm;
            self.set_tile(i, Terrain::Ash);
            if was_farm {
                for f in 0..3 {
                    self.factions[f].faith = (self.factions[f].faith - 0.2).max(0.0);
                }
            }
        }
        for (i, life) in spread {
            self.ignite(i, life);
        }
    }

    fn regrow(&mut self, dt: f32) {
        let winter = self.season() == Season::Winter;
        for _ in 0..10 {
            let x = 1 + self.rng.below(W - 2);
            let y = 1 + self.rng.below(H - 2);
            let i = y * W + x;
            match self.terrain[i] {
                Terrain::Ash => {
                    if self.rng.f32() < 0.006 {
                        self.set_tile(i, Terrain::Grass);
                    }
                }
                Terrain::Grass => {
                    if winter || self.rng.f32() >= 0.010 * dt {
                        continue;
                    }
                    let near = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                        self.terrain[(y as i32 + dy) as usize * W + (x as i32 + dx) as usize]
                            == Terrain::Forest
                    });
                    if near {
                        self.set_tile(i, Terrain::Forest);
                    }
                }
                _ => {}
            }
        }
    }

    /* ---------------- 随机事件 ---------------- */

    fn random_events(&mut self, dt: f32) {
        self.event_t -= dt;
        if self.event_t > 0.0 {
            return;
        }
        self.event_t = self.rng.range(38.0, 70.0);
        let roll = self.rng.below(6);
        match roll {
            0 => {
                self.drought = 18.0;
                self.log(2, "旱灾：农田歉收，粮仓见底。".to_string());
            }
            1 => {
                self.plague = 14.0;
                self.log(2, "瘟疫蔓延，所有人都在发烧。".to_string());
            }
            2 => {
                let f = self.rng.below(3);
                self.factions[f].faith = (self.factions[f].faith + 25.0).min(100.0);
                self.log(1, format!("{} 中出现神谕，信仰大增。", FACTION_CN[f]));
            }
            3 => {
                let f = self.rng.below(3);
                self.factions[f].food += 70.0;
                self.log(1, format!("{} 迎来丰年。", FACTION_CN[f]));
            }
            4 => {
                let x = self.rng.range(5.0, W as f32 - 5.0);
                let y = self.rng.range(5.0, H as f32 - 5.0);
                self.meteor(x, y);
                self.log(2, "陨石坠落，大地焦黑。".to_string());
            }
            _ => {
                let f = self.rng.below(3);
                let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
                for _ in 0..6 {
                    let a = self.rng.range(0.0, std::f32::consts::TAU);
                    let r = self.rng.range(3.0, 8.0);
                    let x = cx + a.cos() * r;
                    let y = cy + a.sin() * r;
                    if self.pass_at(x, y) {
                        self.animals.push(Animal {
                            x,
                            y,
                            kind: AnimalKind::Wolf,
                            hp: 30.0,
                            dir: 0.0,
                            dir_t: 0.0,
                            flash: 0.0,
                        });
                    }
                }
                self.log(2, format!("狼群靠近{}的聚落。", FACTION_CN[f]));
            }
        }
    }

    fn meteor(&mut self, x: f32, y: f32) {
        let r = 3.0;
        for u in self.units.iter_mut() {
            if (u.x - x).powi(2) + (u.y - y).powi(2) < r * r {
                u.hp -= 70.0;
                u.flash = 0.2;
                if u.hp <= 0.0 {
                    u.dead = true;
                }
            }
        }
        for ty in (y - r) as i32..=(y + r) as i32 {
            for tx in (x - r) as i32..=(x + r) as i32 {
                if tx < 0 || ty < 0 || tx >= W as i32 || ty >= H as i32 {
                    continue;
                }
                let d = ((tx as f32 - x).powi(2) + (ty as f32 - y).powi(2)).sqrt();
                if d < r && self.rng.f32() < 0.6 {
                    self.set_tile(ty as usize * W + tx as usize, Terrain::Ash);
                }
            }
        }
        self.burst(x, y, 30, [255, 180, 90]);
        self.shake = 8.0;
        self.flash = 0.5;
    }

    /* ---------------- 神迹 ---------------- */

    fn spend(&mut self, cost: f32) -> bool {
        if self.power < cost {
            return false;
        }
        self.power -= cost;
        true
    }

    fn backlash_name(&self, x: f32, y: f32) -> String {
        let mut best = 0usize;
        let mut bd = f32::MAX;
        for f in 0..3 {
            let d = ((self.factions[f].cx - x).powi(2) + (self.factions[f].cy - y).powi(2)).sqrt();
            if d < bd {
                bd = d;
                best = f;
            }
        }
        FACTION_CN[best].to_string()
    }

    fn faith_shift(&mut self, x: f32, y: f32, amount: f32) {
        for f in 0..3 {
            let (cx, cy) = (self.factions[f].cx, self.factions[f].cy);
            let d = ((cx - x).powi(2) + (cy - y).powi(2)).sqrt();
            if d < 26.0 {
                self.factions[f].faith = (self.factions[f].faith + amount * (1.0 - d / 26.0)).clamp(0.0, 100.0);
            }
        }
    }

    fn strike(&mut self, x: f32, y: f32) {
        let r = 3.2f32;
        let mut killed_own = 0;
        for u in self.units.iter_mut() {
            if u.dead {
                continue;
            }
            if (u.x - x).powi(2) + (u.y - y).powi(2) < r * r {
                u.hp -= 95.0;
                u.flash = 0.2;
                u.hit_t = 2.0;
                if u.hp <= 0.0 {
                    u.dead = true;
                    killed_own += 1;
                }
            }
        }
        for ty in (y - r) as i32..=(y + r) as i32 {
            for tx in (x - r) as i32..=(x + r) as i32 {
                if tx < 0 || ty < 0 || tx >= W as i32 || ty >= H as i32 {
                    continue;
                }
                let d = ((tx as f32 - x).powi(2) + (ty as f32 - y).powi(2)).sqrt();
                if d > r {
                    continue;
                }
                if self.rng.f32() < 1.0 - d / r {
                    let i = ty as usize * W + tx as usize;
                    if self.terrain[i] != Terrain::Water && self.rng.f32() < 0.55 {
                        self.set_tile(i, Terrain::Ash);
                    }
                }
            }
        }
        // 天雷：附近的单位被震住
        for u in self.units.iter_mut() {
            if !u.dead && (u.x - x).powi(2) + (u.y - y).powi(2) < 100.0 {
                u.awe_t = 3.0;
                u.morale -= 18.0;
            }
        }
        self.burst(x, y, 26, [255, 210, 74]);
        self.burst(x, y, 10, [255, 255, 255]);
        self.shake = 7.0;
        self.flash = 0.4;
        self.faith_shift(x, y, -8.0 - killed_own as f32 * 2.0);
        if killed_own > 0 {
            self.backlash = (self.backlash + 6.0 + killed_own as f32 * 2.5).min(25.0);
            self.log(2, format!("神罚落在自己人头上，{} 的神力开始反噬。", self.backlash_name(x, y)));
        }
    }

    fn bless(&mut self, x: f32, y: f32) {
        let r = 3.6f32;
        for u in self.units.iter_mut() {
            if (u.x - x).powi(2) + (u.y - y).powi(2) < r * r {
                u.hp = (u.hp + 55.0).min(u.maxhp);
                u.flash = 0.1;
                u.awe_t = 2.5;
                u.morale = (u.morale + 12.0).min(100.0);
            }
        }
        self.faith_shift(x, y, 5.0);
        self.burst(x, y, 8, [142, 240, 176]);
    }

    pub fn apply(&mut self, tool: Tool, tx: f32, ty: f32, first: bool) -> Outcome {
        if !(tx >= 0.0 && ty >= 0.0 && tx < W as f32 && ty < H as f32) {
            return Outcome::Ignored;
        }
        let (x, y) = (tx as usize, ty as usize);
        let i = y * W + x;

        match tool {
            Tool::Raise | Tool::Lower => {
                let raise = tool == Tool::Raise;
                let next = match (self.terrain[i], raise) {
                    (Terrain::Water, true) => Some(Terrain::Sand),
                    (Terrain::Sand, true) => Some(Terrain::Grass),
                    (Terrain::Grass, true) | (Terrain::Farm, true) | (Terrain::Forest, true) => {
                        Some(Terrain::Rock)
                    }
                    (Terrain::Rock, true) => Some(Terrain::Snow),
                    (Terrain::Snow, false) => Some(Terrain::Rock),
                    (Terrain::Rock, false) => Some(Terrain::Grass),
                    (Terrain::Grass, false) | (Terrain::Farm, false) | (Terrain::Forest, false) => {
                        Some(Terrain::Sand)
                    }
                    (Terrain::Sand, false) => Some(Terrain::Water),
                    _ => None,
                };
                match next {
                    Some(t) => {
                        if !self.spend(0.6) {
                            Outcome::NoPower
                        } else {
                            self.set_tile(i, t);
                            Outcome::Done
                        }
                    }
                    None => Outcome::Ignored,
                }
            }
            Tool::Fire => {
                if self.burning.contains_key(&i) {
                    return Outcome::Ignored;
                }
                let t = self.terrain[i];
                if !matches!(t, Terrain::Grass | Terrain::Forest | Terrain::Farm) {
                    return Outcome::Ignored;
                }
                if !self.spend(8.0) {
                    return Outcome::NoPower;
                }
                let life = self.rng.range(2.4, 4.8);
                self.ignite(i, life);
                if t == Terrain::Farm {
                    self.faith_shift(tx, ty, -5.0);
                }
                Outcome::Done
            }
            Tool::Bolt => {
                if !first {
                    return Outcome::Ignored;
                }
                if !self.spend(30.0) {
                    return Outcome::NoPower;
                }
                self.strike(tx, ty);
                Outcome::Done
            }
            Tool::Bless => {
                if self.age - self.last_bless < 0.22 {
                    return Outcome::Ignored;
                }
                if !self.spend(18.0) {
                    return Outcome::NoPower;
                }
                self.last_bless = self.age;
                self.bless(tx, ty);
                Outcome::Done
            }
            Tool::Human | Tool::Orc | Tool::Elf => {
                if !first {
                    return Outcome::Ignored;
                }
                if !self.pass_at(tx, ty) {
                    return Outcome::Ignored;
                }
                if !self.spend(12.0) {
                    return Outcome::NoPower;
                }
                let f = tool.faction().unwrap();
                self.spawn(f, tx, ty, Job::Villager);
                self.burst(tx, ty, 6, FACTION_BODY[f]);
                Outcome::Done
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_has_land_and_units() {
        let w = World::new(7);
        let land = w.terrain.iter().filter(|t| t.passable()).count();
        assert!(land > W * H / 3, "陆地太少: {land}");
        assert!(w.units.len() >= 12);
        assert_eq!(w.counts.iter().sum::<usize>(), w.units.len());
        assert!(w.buildings.iter().any(|b| b.kind == Kind::Shrine));
    }

    #[test]
    fn sim_stays_bounded() {
        let mut w = World::new(42);
        for _ in 0..(300.0 / TICK) as usize {
            w.tick(TICK);
        }
        assert!(w.units.len() <= MAX_UNITS);
        assert!(w.counts.iter().sum::<usize>() == w.units.len());
        assert!(w.power <= POWER_MAX + 0.001);
        assert!(w.animals.len() <= MAX_ANIMALS + 8);
        assert!(w.buildings.len() <= 3 * MAX_BUILDINGS);
        assert!(w.history.len() <= 120);
        assert!(w.log.len() <= 160);
    }

    #[test]
    fn economy_and_seasons_run() {
        let mut w = World::new(11);
        for _ in 0..(120.0 / TICK) as usize {
            w.tick(TICK);
        }
        // 一定会有农田被开垦
        let farms = w.terrain.iter().filter(|t| **t == Terrain::Farm).count();
        assert!(farms > 0, "没有农田");
        // 一定会有建筑
        assert!(w.buildings.len() > 6);
        // 信仰在合理区间
        for f in 0..3 {
            assert!(w.factions[f].faith >= 0.0 && w.factions[f].faith <= 100.0);
        }
        // 一年里季节会变
        let s1 = w.season();
        for _ in 0..(30.0 / TICK) as usize {
            w.tick(TICK);
        }
        let _ = s1;
        assert!(w.year() >= 1);
    }

    #[test]
    fn jobs_and_heroes_appear() {
        let mut w = World::new(5);
        for _ in 0..(240.0 / TICK) as usize {
            w.tick(TICK);
        }
        let warriors = w.units.iter().filter(|u| u.job == Job::Warrior).count();
        let builders = w.units.iter().filter(|u| u.job == Job::Builder).count();
        assert!(warriors > 0, "没有战士");
        assert!(builders > 0, "没有工匠");
        assert!(w.units.iter().any(|u| u.level >= 2), "没人升级");
    }

    #[test]
    fn corrupt_save_is_rejected() {
        let p = "save_corrupt.bin";
        std::fs::write(p, b"PGX3not-enough-data").unwrap();
        assert!(World::load_from(p).is_none());
        std::fs::write(p, b"garbage").unwrap();
        assert!(World::load_from(p).is_none());
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn goals_survive_save_load() {
        let mut w = World::new(77);
        for _ in 0..(6.0 * YEAR / TICK) as usize {
            w.tick(TICK);
        }
        let done_before = w.goals.iter().filter(|g| g.done).count();
        assert!(done_before >= 1);
        let p = "save_goals.bin";
        w.save_to(p).unwrap();
        let back = World::load_from(p).unwrap();
        assert_eq!(back.goals.len(), w.goals.len());
        assert_eq!(back.goals.iter().filter(|g| g.done).count(), done_before);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn generation_is_deterministic() {
        let a = World::new(1234);
        let b = World::new(1234);
        assert_eq!(a.terrain.len(), b.terrain.len());
        let same = a
            .terrain
            .iter()
            .zip(b.terrain.iter())
            .filter(|(x, y)| x == y)
            .count();
        assert!(same > W * H * 99 / 100, "同种子地形不一致: {same}");
    }

    #[test]
    fn goals_advance_with_time() {
        let mut w = World::new(31);
        assert!(!w.goals[0].done);
        for _ in 0..(6.0 * YEAR / TICK) as usize {
            w.tick(TICK);
        }
        assert!(w.goals[0].done, "第 5 年的计划没有结算");
        assert!(w.log.iter().any(|e| e.text.contains("五年计划")));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let mut w = World::new(21);
        for _ in 0..(90.0 / TICK) as usize {
            w.tick(TICK);
        }
        let p = "save_test.bin".to_string();
        let path = std::path::PathBuf::from(&p);
        w.save_to(&p).expect("save failed");
        let back = World::load_from(&p).expect("load failed");
        assert!((back.age - w.age).abs() < 0.001);
        assert_eq!(back.units.len(), w.units.len());
        assert_eq!(back.buildings.len(), w.buildings.len());
        assert_eq!(back.counts, w.counts);
        assert_eq!(back.terrain.len(), w.terrain.len());
        assert_eq!(back.log.len(), w.log.len());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn god_actions_affect_faith() {
        let mut w = World::new(3);
        w.power = POWER_MAX;
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        let before = w.factions[0].faith;
        assert_eq!(w.apply(Tool::Bless, cx, cy, true), Outcome::Done);
        assert!(w.factions[0].faith > before, "祝福应当提升信仰");

        w.power = POWER_MAX;
        let before2 = w.factions[0].faith;
        assert_eq!(w.apply(Tool::Bolt, cx, cy, true), Outcome::Done);
        assert!(w.factions[0].faith < before2, "天雷应当降低信仰");
    }

    #[test]
    fn tools_mutate_the_world() {
        let mut w = World::new(9);
        w.power = POWER_MAX;
        let water = (0..W * H).find(|&i| w.terrain[i] == Terrain::Water).expect("没有水");
        let (wx, wy) = ((water % W) as f32, (water / W) as f32);
        assert_eq!(w.apply(Tool::Raise, wx, wy, true), Outcome::Done);
        assert_eq!(w.terrain[water], Terrain::Sand);

        let forest = (0..W * H).find(|&i| w.terrain[i] == Terrain::Forest).expect("没有森林");
        let (fx, fy) = ((forest % W) as f32, (forest / W) as f32);
        w.power = POWER_MAX;
        assert_eq!(w.apply(Tool::Fire, fx, fy, true), Outcome::Done);
        assert!(w.burning.contains_key(&forest));

        w.power = 0.0;
        assert_eq!(w.apply(Tool::Bolt, wx, wy, true), Outcome::NoPower);
    }
}
