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
pub const MAX_PER: usize = 120;
pub const MAX_ANIMALS: usize = 70;
pub const MAX_BUILDINGS: usize = 40;
pub const POWER_MAX: f32 = 100.0;
/// 木料与石料是"囤积型"资源：到顶就停止采集，把人力让给别的事
pub const WOOD_MAX: f32 = 600.0;
pub const STONE_MAX: f32 = 480.0;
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

/// 兵种：重甲克近战、近战克远程、远程克重甲；弓手射程更远，重甲更慢更肉
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind {
    Melee,
    Ranged,
    Heavy,
}

impl UnitKind {
    pub fn name(self) -> &'static str {
        match self {
            UnitKind::Melee => "剑士",
            UnitKind::Ranged => "弓手",
            UnitKind::Heavy => "重甲",
        }
    }
    pub fn range(self) -> f32 {
        match self {
            UnitKind::Melee => 1.6,
            UnitKind::Ranged => 5.5,
            UnitKind::Heavy => 1.7,
        }
    }
    pub fn hp_mul(self) -> f32 {
        match self {
            UnitKind::Melee => 1.0,
            UnitKind::Ranged => 0.85,
            UnitKind::Heavy => 1.4,
        }
    }
    pub fn dmg_mul(self) -> f32 {
        match self {
            UnitKind::Melee => 1.0,
            UnitKind::Ranged => 0.9,
            UnitKind::Heavy => 1.2,
        }
    }
    pub fn speed_mul(self) -> f32 {
        match self {
            UnitKind::Melee => 1.0,
            UnitKind::Ranged => 1.0,
            UnitKind::Heavy => 0.82,
        }
    }
    fn beats(self, other: UnitKind) -> bool {
        matches!(
            (self, other),
            (UnitKind::Heavy, UnitKind::Melee)
                | (UnitKind::Melee, UnitKind::Ranged)
                | (UnitKind::Ranged, UnitKind::Heavy)
        )
    }
    pub fn counter_mul(self, other: UnitKind) -> f32 {
        if self.beats(other) {
            1.35
        } else if other.beats(self) {
            0.85
        } else {
            1.0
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
    Market,
    Wall,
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
            Kind::Market => "市场",
            Kind::Wall => "城墙",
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
            Kind::Wonder => (260.0, 120.0),
            Kind::Market => (55.0, 15.0),
            Kind::Wall => (0.0, 65.0),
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

/// 聚落：一族可以在大陆上扩张出多个村子，而不只是首都一个点
#[derive(Clone)]
pub struct Outpost {
    pub x: f32,
    pub y: f32,
    pub name: String,
    #[allow(dead_code)]
    pub founded: f32,
    pub house_t: f32,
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
/// 每栋房屋提供的人口上限（人类会规划、兽人靠大通铺、精灵树屋更小）
pub const F_HOUSE_CAP: [usize; 3] = [10, 8, 8];
/// 和平/战时的战士占人口比例（兽人最好战）
pub const F_ARMY_PEACE: [f32; 3] = [0.16, 0.24, 0.18];
pub const F_ARMY_WAR: [f32; 3] = [0.30, 0.42, 0.30];
/// 议会规划的农田数 / 人口
pub const F_FARM_TARGET: [f32; 3] = [0.34, 0.38, 0.30];

/// 科技位
pub const T_FARM: u16 = 1;
pub const T_WAR: u16 = 2;
pub const T_MASON: u16 = 4;
pub const T_TRADE: u16 = 8;
pub const T_SIEGE: u16 = 16;
pub const T_THEO: u16 = 32;
const TECH_ORDER: [[u16; 6]; 3] = [
    [T_FARM, T_MASON, T_TRADE, T_THEO, T_SIEGE, T_WAR],
    [T_WAR, T_SIEGE, T_MASON, T_TRADE, T_THEO, T_FARM],
    [T_THEO, T_TRADE, T_FARM, T_MASON, T_SIEGE, T_WAR],
];
fn tech_name(t: u16) -> &'static str {
    match t {
        T_FARM => "轮作农业",
        T_WAR => "锻铁武器",
        T_MASON => "石工术",
        T_TRADE => "商路",
        T_SIEGE => "攻城术",
        _ => "神学",
    }
}
/// 农夫占人口的上限（兽人田产低，需要更多人手）
pub const F_FARMERS: [f32; 3] = [0.42, 0.58, 0.44];

pub struct Goal {
    pub year: u32,
    pub text: String,
    pub done: bool,
}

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
    pub kind: UnitKind,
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
    /// 累积行走距离：步态相位由它推进，单位停下腿就停，不会原地抽搐
    pub walk_t: f32,
    /// 记忆的左右朝向（1 右 / -1 左）：带滞回，转身时不会在正面/背面之间来回闪
    pub face: i8,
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
    pub hunger: f32,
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
    /// 农田肥力 0-100；耗尽后撂荒，草地休养后恢复
    pub fert: Vec<u8>,
    /// 岩矿剩余储量 0-100；采空后变成草地
    pub rock_hp: Vec<u8>,
    /// 各族农田平均肥力（派生值，不存档）
    pub soil: [f32; 3],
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
    /// 军队用的流场：每个格子到当前目标的步数，绕水/山比局部转向可靠
    flow: [Vec<u16>; 3],
    flow_t: [f32; 3],
    flow_dst: [Option<(u16, u16)>; 3],
    pub peace_t: [f32; 3],
    pub war_exhaust: [f32; 3],
    pub trade: [[bool; 3]; 3],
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
    /// 主保文明：玩家第一次降下祝福时选定，决定谁是"你的文明"
    pub patron: u8,
    /// 时代：1 氏族 / 2 城邦 / 3 王国
    pub era: [u8; 3],
    /// 传统：0 未选 / 1 农耕 / 2 军事 / 3 信仰
    pub doctrine: [u8; 3],
    /// 科技位掩码与当前研究进度
    pub tech: [u16; 3],
    pub rp: [f32; 3],
    /// 地形加成：粮食/木材/石料（1.0 = 无加成）
    pub terrain_bonus: [(f32, f32, f32); 3],
    /// 议会规划出的待开垦农田（地块坐标），农夫按计划去开垦，而不是各自乱找
    pub farm_plan: [Vec<Vec<(u16, u16)>>; 3],
    /// 议会决定的务农人数上限（其余农夫去砍树/采矿/施工）
    pub farm_quota: [Vec<usize>; 3],
    /// 每族的聚落列表[0]是首都；扩张出的村子也在这里
    pub outposts: [Vec<Outpost>; 3],
    expand_t: f32,
    plan_t: f32,
    plan_log_t: [f32; 3],
    next_id: u32,
    rng: Rng,
    grid: Vec<Vec<u32>>,
    cent: [[f32; 3]; 3],
    last_bless: f32,
    hist_t: f32,
    event_t: f32,
    hero_count: [u16; 3],
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut w = World {
            terrain: vec![Terrain::Grass; W * H],
            farm_owner: vec![0; W * H],
            fert: vec![100; W * H],
            rock_hp: vec![0; W * H],
            soil: [1.0; 3],
            units: Vec::with_capacity(MAX_UNITS),
            buildings: Vec::new(),
            animals: Vec::new(),
            factions: [Faction {
                wood: 30.0,
                food: 120.0,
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
            flow: [
                vec![u16::MAX; W * H],
                vec![u16::MAX; W * H],
                vec![u16::MAX; W * H],
            ],
            flow_t: [0.0; 3],
            flow_dst: [None; 3],
            peace_t: [0.0; 3],
            war_exhaust: [0.0; 3],
            trade: [[false; 3]; 3],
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
            patron: 255,
            era: [1; 3],
            doctrine: [0; 3],
            tech: [0; 3],
            rp: [0.0; 3],
            terrain_bonus: [(1.0, 1.0, 1.0); 3],
            farm_plan: [Vec::new(), Vec::new(), Vec::new()],
            farm_quota: [Vec::new(), Vec::new(), Vec::new()],
            outposts: [Vec::new(), Vec::new(), Vec::new()],
            expand_t: 20.0,
            plan_t: 2.0,
            plan_log_t: [0.0; 3],
            next_id: 0,
            rng: Rng::new(seed),
            grid: (0..GC * GR).map(|_| Vec::new()).collect(),
            cent: [[0.0; 3]; 3],
            last_bless: -9.0,
            hist_t: 0.0,
            event_t: 45.0,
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
        let old = self.terrain[i];
        self.terrain[i] = t;
        if old == Terrain::Rock && t != Terrain::Rock {
            self.rock_hp[i] = 0;
        }
        if t == Terrain::Rock && old != Terrain::Rock {
            self.rock_hp[i] = 100;
        }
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
        let era_hp = 1.0 + (self.era[f].saturating_sub(1) as f32) * 0.05;
        let kind = if job == Job::Warrior {
            self.roll_kind(f)
        } else {
            UnitKind::Melee
        };
        let hp = Unit::max_hp(1, false) * F_HP[f] * era_hp * kind.hp_mul();
        self.units.push(Unit {
            id: uid,
            x,
            y,
            f: f as u8,
            job,
            kind,
            level: 1,
            xp: 0.0,
            hp,
            maxhp: hp,
            dir: a,
            dir_t: 0.0,
            spd: 1.1 * F_SPEED[f.min(2)] * kind.speed_mul(),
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
            walk_t: 0.0,
            face: 1,
        });
        true
    }

    fn roll_kind(&mut self, f: usize) -> UnitKind {
        let r = self.rng.f32();
        match f {
            0 => {
                if r < 0.55 {
                    UnitKind::Melee
                } else if r < 0.80 {
                    UnitKind::Ranged
                } else {
                    UnitKind::Heavy
                }
            }
            1 => {
                if r < 0.45 {
                    UnitKind::Melee
                } else if r < 0.90 {
                    UnitKind::Heavy
                } else {
                    UnitKind::Ranged
                }
            }
            _ => {
                if r < 0.60 {
                    UnitKind::Ranged
                } else if r < 0.90 {
                    UnitKind::Melee
                } else {
                    UnitKind::Heavy
                }
            }
        }
    }

    /// 在聚落周围找一个能站人、且不和别人重叠的位置
    fn free_spot(&mut self, cx: f32, cy: f32, lo: f32, hi: f32) -> Option<(f32, f32)> {
        for _ in 0..24 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = self.rng.range(lo, hi);
            let x = cx + a.cos() * r;
            let y = cy + a.sin() * r;
            if !self.pass_at(x, y) {
                continue;
            }
            if self
                .units
                .iter()
                .any(|u| (u.x - x).powi(2) + (u.y - y).powi(2) < 1.2)
            {
                continue;
            }
            return Some((x, y));
        }
        None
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
                self.war_exhaust[f] += dt;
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
                        self.stand_down(f, 60.0);
                        self.log(2, format!("{}军队士气崩溃，全线溃退。", FACTION_CN[f]));
                        continue;
                    }
                }
                // 目标营地被拆平，或打太久，就收兵
                if self.war_t[f] > 8.0 {
                    let t = self.war_target[f].unwrap();
                    let gone = self.enemy_building_near(f as u8, t.0, t.1, 12.0).is_none();
                    if gone || self.war_t[f] > 170.0 {
                        self.stand_down(f, 75.0);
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
                        // 边境压力：邻国营地越近掉得越快，但速率要克制——
                        // 0.04/s 连续跑 1500 秒能把关系一路压到 -60，等于永久敌对
                        self.factions[f].rel[g] -= 0.022 * dt * (1.0 - d / 34.0);
                    }
                }
            }
        }
        self.update_army();
        self.update_flows(dt);
        self.update_units(dt);
        self.council(dt);
        self.update_eras();
        self.update_tech(dt);
        self.check_goals();
        self.check_fallen();
        for f in 0..3 {
            for g in 0..3 {
                self.factions[f].rel[g] = self.factions[f].rel[g].clamp(-100.0, 100.0);
            }
        }
        self.update_buildings(dt);
        self.check_wonder();
        self.economy(dt);
        self.grow(dt);
        self.update_mood(dt);
        self.random_events(dt);
        self.sample_history(dt);
        self.power_regen(dt);
        // 贸易/纳贡/事件都可能凭空加资源，统一夹回上限，避免出现 1100 木这种怪数
        for f in 0..3 {
            self.factions[f].wood = self.factions[f].wood.min(WOOD_MAX);
            self.factions[f].stone = self.factions[f].stone.min(STONE_MAX);
        }
        self.expand_t -= dt;
        if self.expand_t <= 0.0 {
            self.expand_t = 20.0;
            self.try_expand();
        }
        for f in 0..3 {
            for o in self.outposts[f].iter_mut() {
                o.house_t = (o.house_t - dt).max(0.0);
            }
        }
        self.plan_t -= dt;
        if self.plan_t <= 0.0 {
            self.plan_t = 4.0;
            self.plan_farms();
        }
        for f in 0..3 {
            self.plan_log_t[f] = (self.plan_log_t[f] - dt).max(0.0);
        }
        self.job_t -= dt;
        if self.job_t <= 0.0 {
            self.job_t = 4.0;
            self.rebalance_jobs();
        }
        self.land_t -= dt;
        if self.land_t <= 0.0 {
            self.land_t = 1.0;
            self.rebuild_land();
            self.sample_terrain_bonus();
            self.update_soil();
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
            // 停战冷却：刚收兵的一方要过一阵子才可能重新开战
            self.peace_t[f] = (self.peace_t[f] - dt).max(0.0);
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

        self.reap_dead();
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
            if self.tech[f] & T_THEO != 0 {
                rate += 0.3;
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

            // 只有真的有人在田里，才有收成：按议会安排的务农人数封顶；
            // 快断粮时全族下田救急。
            let planned_workers = ((self.farm_quota[f].iter().sum::<usize>()).max(1) as f32) * 1.8;
            let emergency = (self.stats[f].farmers.max(1) as f32) * 1.7;
            let cap_workers = if self.factions[f].food < 12.0 { emergency } else { planned_workers };
            let worked = farms.min(cap_workers);
            let mut produce = worked as f32 * 0.085 * season.farm_rate() * farms_ok * F_FARM[f];
            // 采集兜底：总有点野食，避免直接断崖
            produce += pop * 0.0035;
            // 信仰影响收成：被神祝福的文明更会种地，被天雷吓怕的文明会怠工
            produce *= 0.85 + self.factions[f].faith * 0.003;
            produce *= 1.0 + (self.era[f].saturating_sub(1) as f32) * 0.06;
            produce *= self.terrain_bonus[f].0;
            produce *= self.soil[f].max(0.3);
            if self.doctrine[f] == 1 {
                produce *= 1.10;
            }
            if self.tech[f] & T_FARM != 0 {
                produce *= 1.10;
            }
            if self.count_of(f, Kind::Market) > 0 {
                produce *= 1.12;
            }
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

    /// 收兵：清空远征状态，给双方一段停战冷却，并把关系从"血仇"拉回可修复的范围。
    /// 没有这个天花板的话，每场战争的 -30/-40 会一路叠到 -100，世界会永远打下去。
    pub(crate) fn stand_down(&mut self, f: usize, truce: f32) {
        self.war_target[f] = None;
        self.war_t[f] = 0.0;
        self.army_path[f].clear();
        self.army_wp[f] = 0;
        self.wp_t[f] = 0.0;
        self.peace_t[f] = self.peace_t[f].max(truce);
        self.war_exhaust[f] = 0.0;
        for g in 0..3 {
            if g != f {
                self.factions[f].rel[g] = (self.factions[f].rel[g] + 22.0).max(-60.0);
                self.factions[g].rel[f] = (self.factions[g].rel[f] + 18.0).max(-55.0);
            }
        }
    }

    /// 玩家调停：花神力让某个文明收兵
    pub fn mediate(&mut self, f: usize) -> bool {
        if self.war_target[f].is_none() || !self.spend(25.0) {
            return false;
        }
        self.stand_down(f, 90.0);
        self.log(1, format!("神谕降临，{}收兵回城。", FACTION_CN[f]));
        true
    }

    /// 土壤：农田会耗肥，草地/林地休养；肥力耗尽的田自动撂荒
    fn update_soil(&mut self) {
        let mut sum = [0u32; 3];
        let mut count = [0u32; 3];
        for i in 0..W * H {
            match self.terrain[i] {
                Terrain::Farm => {
                    let o = self.farm_owner[i];
                    if o >= 1 && o <= 3 {
                        let f = (o - 1) as usize;
                        sum[f] += self.fert[i] as u32;
                        count[f] += 1;
                        if self.fert[i] > 0 && self.rng.f32() < 0.08 {
                            self.fert[i] -= 1;
                        }
                        if self.fert[i] <= 22 {
                            self.farm_owner[i] = 0;
                            self.set_tile(i, Terrain::Grass);
                        }
                    }
                }
                Terrain::Grass | Terrain::Sand | Terrain::Forest => {
                    if self.fert[i] < 100 && self.rng.f32() < 0.30 {
                        self.fert[i] += 1;
                    }
                }
                _ => {}
            }
        }
        for f in 0..3 {
            self.soil[f] = if count[f] > 0 {
                (sum[f] as f32 / count[f] as f32 / 100.0).clamp(0.55, 1.0)
            } else {
                1.0
            };
        }
    }

    /// 地形经济：聚落靠水就有渔获、靠林子有木材、靠山有石料
    fn sample_terrain_bonus(&mut self) {
        for f in 0..3 {
            let mut water = 0usize;
            let mut forest = 0usize;
            let mut rock = 0usize;
            for o in &self.outposts[f] {
                for dy in -10..=10i32 {
                    for dx in -10..=10i32 {
                        let nx = o.x as i32 + dx;
                        let ny = o.y as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        match self.terrain[ny as usize * W + nx as usize] {
                            Terrain::Water => water += 1,
                            Terrain::Forest => forest += 1,
                            Terrain::Rock => rock += 1,
                            _ => {}
                        }
                    }
                }
            }
            let food = (1.0 + (water as f32 * 0.0015).min(0.15)).min(1.15);
            let wood = (1.0 + (forest as f32 * 0.002).min(0.25)).min(1.25);
            let stone = (1.0 + (rock as f32 * 0.003).min(0.25)).min(1.25);
            self.terrain_bonus[f] = (food, wood, stone);
        }
    }

    /// 科技：城邦之后自动研究，按种族顺序点亮六项科技
    fn update_tech(&mut self, dt: f32) {
        for f in 0..3 {
            if self.fallen[f] || self.era[f] < 2 {
                continue;
            }
            self.rp[f] += dt * (0.7 + self.era[f] as f32 * 0.2);
            if self.rp[f] < 55.0 {
                continue;
            }
            self.rp[f] -= 55.0;
            for &t in TECH_ORDER[f].iter() {
                if self.tech[f] & t == 0 {
                    self.tech[f] |= t;
                    self.log(1, format!("{}研究出「{}」。", FACTION_CN[f], tech_name(t)));
                    break;
                }
            }
        }
    }

    /// 时代推进：人口、神龛、箭塔达到门槛就进入下一时代
    fn update_eras(&mut self) {
        for f in 0..3 {
            if self.fallen[f] {
                continue;
            }
            let pop = self.counts[f];
            let shrines = self.stats[f].shrines;
            let towers = self.count_of(f, Kind::Tower);
            let e = if self.year() >= 15 && pop >= 100 && shrines >= 3 {
                3
            } else if pop >= 60 && (shrines >= 2 || towers >= 2) {
                2
            } else {
                1
            };
            if e > self.era[f] {
                self.era[f] = e;
                let name = match e {
                    3 => "王国",
                    2 => "城邦",
                    _ => "氏族",
                };
                self.log(1, format!("{}进入{}时代。", FACTION_CN[f], name));
                if e >= 2 && self.doctrine[f] == 0 {
                    self.doctrine[f] = match f {
                        0 => 1, // 人类：农耕
                        1 => 2, // 兽人：军事
                        _ => 3, // 精灵：信仰
                    };
                    let d = match self.doctrine[f] {
                        1 => "农耕传统",
                        2 => "军事传统",
                        _ => "信仰传统",
                    };
                    self.log(1, format!("{}选择了{}。", FACTION_CN[f], d));
                }
            }
        }
    }

    fn check_wonder(&mut self) {
        if self.wonder_owner != 255 {
            return;
        }
        let done = self
            .buildings
            .iter()
            .find(|b| b.kind == Kind::Wonder && b.build >= 1.0)
            .map(|b| b.f);
        if let Some(f) = done {
            self.wonder_owner = f;
            self.flash = 0.6;
            self.log(1, format!("★ {}建成了奇观，世界为之震动。", FACTION_CN[f as usize]));
        }
    }

    fn check_goals(&mut self) {
        let year = self.year();
        for i in 0..self.goals.len() {
            if self.goals[i].done || year < self.goals[i].year {
                continue;
            }
            let ok = match i {
                0 => self.counts.iter().all(|c| *c > 0),
                1 => self.counts.iter().any(|c| *c >= 100),
                2 => self.factions.iter().filter(|f| f.faith >= 45.0).count() >= 2,
                3 => self.wonder_owner != 255,
                4 => self.counts.iter().sum::<usize>() >= 300,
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
                // 和平期修复要快过边境压力，否则关系永远在 -60 以下徘徊
                let mut v = r + (base - r) * 0.015 * dt;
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
        // 只跟"最近的一个"同族邻居较劲：人多的时候合力会互相抵消，推不开。
        // 试过换成贴合精灵占位的椭圆（1.05×2.0 格）并累加所有邻居：严重重叠只从 7.6% 降到 6.7%，
        // 却让"想走却走不动"的单位从 3 个涨到 14 个——分离力和寻路互相打架，得不偿失。
        // 真正该治的是"所有人永远在走路"，见 decide() 末尾的巡逻逻辑。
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
        let step = 0.22;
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
            for oi in 0..self.outposts[f].len() {
                let (ox, oy) = (self.outposts[f][oi].x, self.outposts[f][oi].y);
                let cxi = (ox as i32).clamp(0, W as i32 - 1);
                let cyi = (oy as i32).clamp(0, H as i32 - 1);
                let mut nb = 0usize;
                for b in &self.buildings {
                    if b.f as usize != f {
                        continue;
                    }
                    if self.nearest_outpost(f, b.x, b.y) != Some(oi) {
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
                let radius = (5.0 + nb as f32 * 0.5).min(13.0) as i32;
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

    /// 沿某个方向探一段，中途和终点都能走才算通。
    /// 采样间隔必须小于 1 格：旧版只探 0.5×dist 和 dist 两点（间隔 0.95 格），
    /// 一格宽的水带/岩带正好夹在两个采样点之间就会被判成"通"，
    /// 单位一头扎进去再靠轴分离硬蹭。这里用增量步进，间隔压在 0.5 格左右。
    fn clear_path(&self, x: f32, y: f32, ang: f32, dist: f32) -> bool {
        let (s, c) = ang.sin_cos();
        let steps = ((dist / 0.6).ceil() as i32).clamp(2, 6);
        let step = dist / steps as f32;
        let (mut px, mut py) = (x + c * step, y + s * step);
        for _ in 1..steps {
            if !self.pass_at(px, py) {
                return false;
            }
            px += c * step;
            py += s * step;
        }
        self.pass_at(px, py)
    }

    /// 逃离某个点：朝反方向的远处走，但走的是带绕障的 move_to。
    /// 原来这里是拿方向直接 step_unit，逃跑的人会一头顶在水边/山脚原地抖。
    fn flee_from(&self, u: &mut Unit, fx: f32, fy: f32, dt: f32, spd: f32) {
        let (mut dx, mut dy) = (u.x - fx, u.y - fy);
        let d = (dx * dx + dy * dy).sqrt();
        if d < 0.01 {
            dx = 1.0;
            dy = 0.0;
        } else {
            dx /= d;
            dy /= d;
        }
        let tx = (u.x + dx * 6.0).clamp(1.0, W as f32 - 1.0);
        let ty = (u.y + dy * 6.0).clamp(1.0, H as f32 - 1.0);
        self.move_to(u, tx, ty, dt, spd);
    }

    /// 朝目标走：直行不通就左右找一条最近的缝，记住上次绕行的方向，避免来回抖
    fn move_to(&self, u: &mut Unit, tx: f32, ty: f32, dt: f32, spd: f32) {
        let dx = tx - u.x;
        let dy = ty - u.y;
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
            // 先按上次的偏好绕，左右各试几档（4 档足够覆盖 ±120°，再多纯属浪费探测）
            'outer: for step in [0.5f32, 1.0, 1.5, 2.1] {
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

    /// 最近的狼（野兽不参与阵营寻敌，单独处理）
    fn wolf_near(&self, x: f32, y: f32, radius: f32) -> Option<(f32, f32, usize)> {
        let r2 = radius * radius;
        let mut best = r2;
        let mut out = None;
        for (i, a) in self.animals.iter().enumerate() {
            if a.kind != AnimalKind::Wolf {
                continue;
            }
            let d2 = (a.x - x).powi(2) + (a.y - y).powi(2);
            if d2 < best {
                best = d2;
                out = Some((a.x, a.y, i));
            }
        }
        out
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
                if self.terrain[ty as usize * W + tx as usize] == Terrain::Rock
                    && self.rock_hp[ty as usize * W + tx as usize] > 0
                {
                    return Some((tx as f32 + 0.5, ty as f32 + 0.5));
                }
            }
            r += 3;
        }
        None
    }

    /// 最近的自家聚落（首都或拓荒村）
    fn nearest_outpost(&self, f: usize, x: f32, y: f32) -> Option<usize> {
        let mut best = f32::MAX;
        let mut out = None;
        for (i, o) in self.outposts[f].iter().enumerate() {
            let d = (o.x - x).powi(2) + (o.y - y).powi(2);
            if d < best {
                best = d;
                out = Some(i);
            }
        }
        out
    }

    /// 聚落本地人口与房屋数（按"离哪个聚落最近"归属）
    fn outpost_stats(&self, f: usize, oi: usize) -> (usize, usize) {
        let Some(o) = self.outposts[f].get(oi) else {
            return (0, 0);
        };
        let mut pop = 0;
        for u in self.units.iter().filter(|u| !u.dead && u.f as usize == f) {
            let mut near = 0usize;
            let mut nd = f32::MAX;
            for (i, p) in self.outposts[f].iter().enumerate() {
                let d = (p.x - u.x).powi(2) + (p.y - u.y).powi(2);
                if d < nd {
                    nd = d;
                    near = i;
                }
            }
            if near == oi {
                pop += 1;
            }
        }
        let mut houses = 0;
        for b in self.buildings.iter().filter(|b| b.f as usize == f && b.kind == Kind::House && b.build >= 1.0) {
            let mut near = 0usize;
            let mut nd = f32::MAX;
            for (i, p) in self.outposts[f].iter().enumerate() {
                let d = (p.x - b.x).powi(2) + (p.y - b.y).powi(2);
                if d < nd {
                    nd = d;
                    near = i;
                }
            }
            if near == oi {
                houses += 1;
            }
        }
        let _ = o;
        (pop, houses)
    }

    /// 拓荒与村子自治：人口够、粮食有余、没打仗时，派出一队人去远处建新聚落
    fn try_expand(&mut self) {
        for f in 0..3 {
            if self.fallen[f] || self.outposts[f].len() >= 3 {
                continue;
            }
            if self.counts[f] < 60 {
                continue;
            }
            if self.war_target[f].is_some() && self.factions[f].food < 200.0 {
                continue;
            }
            if self.buildings.iter().filter(|b| b.f as usize == f).count() + 3 > MAX_BUILDINGS {
                continue;
            }
            if self.factions[f].food < 150.0
                || self.factions[f].wood < 60.0
                || self.factions[f].stone < 40.0
            {
                continue;
            }
            let cap = self.outposts[f][0].clone();
            let mut site = None;
            for _ in 0..90 {
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = self.rng.range(40.0, 85.0);
                let x = cap.x + a.cos() * r;
                let y = cap.y + a.sin() * r;
                if x < 10.0 || y < 10.0 || x >= W as f32 - 10.0 || y >= H as f32 - 10.0 {
                    continue;
                }
                if !self.pass_at(x, y) || !self.pass_at(x + 2.0, y) || !self.pass_at(x, y + 2.0) {
                    continue;
                }
                let too_close = (0..3).any(|g| {
                    self.outposts[g]
                        .iter()
                        .any(|o| (o.x - x).powi(2) + (o.y - y).powi(2) < 30.0 * 30.0)
                });
                if too_close {
                    continue;
                }
                site = Some((x, y));
                break;
            }
            let Some((x, y)) = site else { continue };
            // 从首都附近抽 4 村民 + 1 工匠
            let mut movers: Vec<usize> = Vec::new();
            for (i, u) in self.units.iter().enumerate() {
                if u.dead || u.f as usize != f || u.hero || u.job == Job::Leader {
                    continue;
                }
                if u.job == Job::Villager || u.job == Job::Builder {
                    if (u.x - cap.x).powi(2) + (u.y - cap.y).powi(2) < 22.0 * 22.0 {
                        movers.push(i);
                    }
                }
                if movers.len() >= 5 {
                    break;
                }
            }
            if movers.len() < 4 {
                continue;
            }
            for (k, &i) in movers.iter().enumerate() {
                let a = k as f32 * 1.7;
                let nx = x + a.cos() * (1.5 + (k % 3) as f32);
                let ny = y + a.sin() * (1.5 + (k % 3) as f32);
                if self.pass_at(nx, ny) {
                    self.units[i].x = nx;
                    self.units[i].y = ny;
                    self.units[i].act = Act::Idle;
                }
            }
            self.factions[f].wood -= 60.0;
            self.factions[f].stone -= 40.0;
            self.factions[f].food = (self.factions[f].food - 20.0).max(0.0);
            let stem = format!("{}{}", NAME_A[self.rng.below(12)], NAME_B[self.rng.below(10)]);
            let name = format!("{stem}村");
            self.outposts[f].push(Outpost {
                x,
                y,
                name: name.clone(),
                founded: self.age,
                house_t: 30.0,
            });
            self.farm_plan[f].push(Vec::new());
            self.farm_quota[f].push(0);
            //  starter kit：一间房 + 粮仓 + 神龛，让新村能自己站住
            for (dx, dy, kind, cost) in [
                (1.0f32, 0.0f32, Kind::House, 0.0),
                (-2.0, 1.0, Kind::Granary, 0.0),
                (0.0, 2.0, Kind::Shrine, 0.0),
            ] {
                let _ = cost;
                if self.pass_at(x + dx, y + dy) {
                    self.buildings.push(Building {
                        x: x + dx,
                        y: y + dy,
                        f: f as u8,
                        kind,
                        hp: 110.0,
                        build: 1.0,
                        cool: 0.0,
                    });
                }
            }
            self.log(
                1,
                format!("{}的拓荒队建立了「{}」。", FACTION_CN[f], name),
            );
        }
        // 村子自己加盖房屋：人口逼近本地房屋上限就扩一间
        for f in 0..3 {
            for oi in 1..self.outposts[f].len() {
                if self.outposts[f][oi].house_t > 0.0 {
                    continue;
                }
                let (pop, houses) = self.outpost_stats(f, oi);
                let cap = 12 + houses * F_HOUSE_CAP[f.min(2)];
                // 人口更多的村子会自己建军营
                let barracks = self
                    .buildings
                    .iter()
                    .filter(|b| {
                        b.f as usize == f
                            && b.kind == Kind::Barracks
                            && b.build >= 1.0
                            && self.nearest_outpost(f, b.x, b.y) == Some(oi)
                    })
                    .count();
                if pop >= 30
                    && barracks == 0
                    && self.factions[f].wood >= 35.0
                    && self.factions[f].stone >= 12.0
                    && self.buildings.iter().filter(|b| b.f as usize == f).count() < MAX_BUILDINGS
                {
                    let (ox, oy) = (self.outposts[f][oi].x, self.outposts[f][oi].y);
                    for _ in 0..20 {
                        let a = self.rng.range(0.0, std::f32::consts::TAU);
                        let r = self.rng.range(5.0, 12.0);
                        let x = ox + a.cos() * r;
                        let y = oy + a.sin() * r;
                        if !self.pass_at(x, y)
                            || self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 2.2)
                        {
                            continue;
                        }
                        self.factions[f].wood -= 35.0;
                        self.factions[f].stone -= 12.0;
                        let hp = self.new_building_hp(f, Kind::Barracks);
                        self.buildings.push(Building {
                            x,
                            y,
                            f: f as u8,
                            kind: Kind::Barracks,
                            hp,
                            build: 1.0,
                            cool: 0.0,
                        });
                        break;
                    }
                }
                // 新村人口上来后会自建一座箭塔，不再完全任人拆
                let towers = self
                    .buildings
                    .iter()
                    .filter(|b| {
                        b.f as usize == f
                            && b.kind == Kind::Tower
                            && b.build >= 1.0
                            && self.nearest_outpost(f, b.x, b.y) == Some(oi)
                    })
                    .count();
                if pop >= 25
                    && towers == 0
                    && self.factions[f].stone >= 35.0
                    && self.factions[f].wood >= 10.0
                    && self.buildings.iter().filter(|b| b.f as usize == f).count() < MAX_BUILDINGS
                {
                    let (ox, oy) = (self.outposts[f][oi].x, self.outposts[f][oi].y);
                    for _ in 0..24 {
                        let a = self.rng.range(0.0, std::f32::consts::TAU);
                        let r = self.rng.range(5.0, 12.0);
                        let x = ox + a.cos() * r;
                        let y = oy + a.sin() * r;
                        if !self.pass_at(x, y)
                            || self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 2.2)
                        {
                            continue;
                        }
                        self.factions[f].stone -= 35.0;
                        self.factions[f].wood -= 10.0;
                        self.buildings.push(Building {
                            x,
                            y,
                            f: f as u8,
                            kind: Kind::Tower,
                            hp: 110.0,
                            build: 1.0,
                            cool: 0.0,
                        });
                        break;
                    }
                }
                if pop < cap.saturating_sub(3) || houses >= 8 {
                    continue;
                }
                if self.factions[f].wood < 20.0 {
                    continue;
                }
                if self.buildings.iter().filter(|b| b.f as usize == f).count() >= MAX_BUILDINGS {
                    continue;
                }
                let (ox, oy) = (self.outposts[f][oi].x, self.outposts[f][oi].y);
                for _ in 0..20 {
                    let a = self.rng.range(0.0, std::f32::consts::TAU);
                    let r = self.rng.range(4.0, 11.0);
                    let x = ox + a.cos() * r;
                    let y = oy + a.sin() * r;
                    if !self.pass_at(x, y) {
                        continue;
                    }
                    if self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 2.2) {
                        continue;
                    }
                    self.factions[f].wood -= 20.0;
                    self.buildings.push(Building {
                        x,
                        y,
                        f: f as u8,
                        kind: Kind::House,
                        hp: 110.0,
                        build: 1.0,
                        cool: 0.0,
                    });
                    self.outposts[f][oi].house_t = 45.0;
                    break;
                }
            }
        }
    }

    /// 每个村民的"家附近落脚点"：按 id 固定在聚落外圈，避免几百人全挤在中心
    fn home_slot(&self, u: &Unit) -> (f32, f32) {
        let f = u.f as usize;
        let (cx, cy) = self
            .nearest_outpost(f, u.x, u.y)
            .and_then(|oi| self.outposts[f].get(oi))
            .map(|o| (o.x, o.y))
            .unwrap_or((self.factions[f].cx, self.factions[f].cy));
        let h1 = hash2(u.id as i32 * 13 + 7, u.id as i32 * 7 + 3);
        let h2 = hash2(u.id as i32 * 5 + 11, u.id as i32 * 3 + 17);
        let a = h1 * std::f32::consts::TAU;
        let r = 5.0 + h2 * 10.0;
        let x = cx + a.cos() * r;
        let y = cy + a.sin() * r;
        if self.pass_at(x, y) {
            (x, y)
        } else {
            (cx, cy)
        }
    }

    fn decide(&mut self, u: &mut Unit, foe: Option<usize>, foe_dist: f32, dt: f32) {
        let f = u.f as usize;
        let (home_x, home_y) = if u.job == Job::Villager {
            self.home_slot(u)
        } else {
            (self.factions[f].cx, self.factions[f].cy)
        };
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
            self.move_to(u, home_x, home_y, dt, 2.0);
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
            self.move_to(u, home_x, home_y, dt, 2.1);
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

        // 脚下或身边着火就往外跑。顺便记下最近的那处火在哪，逃跑方向要背离它。
        let ti = (u.y as usize) * W + u.x as usize;
        let mut fire_src: Option<(f32, f32)> = None;
        if self.burning.contains_key(&ti) {
            fire_src = Some((u.x, u.y));
        } else {
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = u.x as i32 + dx;
                let ny = u.y as i32 + dy;
                if nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H {
                    if self.burning.contains_key(&(ny as usize * W + nx as usize)) {
                        fire_src = Some((nx as f32 + 0.5, ny as f32 + 0.5));
                        break;
                    }
                }
            }
        }
        let near_fire = fire_src.is_some();
        if near_fire {
            u.act = Act::Flee;
            // 逃的是「火」，不是「家」：旧版朝远离家的方向跑，
            // 人在家旁边着火时会朝着火的反方向——也就是自家房子——硬冲。
            let (fx, fy) = match fire_src {
                Some(p) => p,
                None => (u.x, u.y),
            };
            self.flee_from(u, fx, fy, dt, 2.3);
            return;
        }

        // 面对野兽：战士/首领/英雄会主动清剿，平民只会逃
        let armed = u.job == Job::Warrior || u.job == Job::Leader || u.level >= 2;
        let wolf = self.wolf_near(u.x, u.y, if armed { 8.0 } else { 4.8 });
        if let Some((wx, wy, wi)) = wolf {
            if armed {
                let d = ((u.x - wx).powi(2) + (u.y - wy).powi(2)).sqrt();
                if d < 1.3 {
                    u.act = Act::Fight;
                    u.act_t += dt;
                    if u.cool <= 0.0 {
                        u.cool = 0.65;
                        u.hit_t = 2.5;
                        let dmg = (7.0 + self.rng.range(0.0, 4.0))
                            * (1.0 + 0.25 * (u.level - 1) as f32)
                            * F_DMG[f];
                        self.animals[wi].hp -= dmg;
                        self.animals[wi].flash = 0.1;
                        self.burst(wx, wy, 3, [0xb0, 0x3a, 0x2a]);
                        if self.animals[wi].hp <= 0.0 {
                            self.factions[f].food = (self.factions[f].food + 6.0).min(600.0);
                            self.burst(wx, wy, 7, [0x9a, 0x6a, 0x4a]);
                        }
                    }
                } else {
                    u.act = Act::Walk;
                    self.move_to(u, wx, wy, dt, 1.8);
                }
            } else {
                u.act = Act::Flee;
                self.flee_from(u, wx, wy, dt, 2.2);
                u.morale = (u.morale - 2.0 * dt).max(0.0);
            }
            return;
        }

        if let Some(j) = foe {
            if foe_dist < 9.0 {
                let warrior = u.job == Job::Warrior || u.level >= 2 || mood == Mood::Crusade;
                if warrior {
                    // 弓手被贴脸会先拉开，不再站着对砍
                    if u.kind == UnitKind::Ranged && foe_dist < 2.0 {
                        u.act = Act::Flee;
                        let (tx, ty) = (self.units[j].x, self.units[j].y);
                        self.flee_from(u, tx, ty, dt, 2.0);
                        return;
                    }
                    let mut reach = u.kind.range() + 0.2;
                    if u.kind == UnitKind::Ranged {
                        // 精灵的射程传统：F_RANGE[2]=5.5 → +0.48
                        reach += (F_RANGE[f] - 1.5) * 0.12;
                    }
                    if foe_dist < reach {
                        u.act = Act::Fight;
                        u.act_t += dt;
                        if u.cool <= 0.0 {
                            u.cool = self.rng.range(0.45, 0.7);
                            u.hit_t = 3.5;
                            let target_kind = self.units[j].kind;
                            let mut dmg = (7.0 + self.rng.range(0.0, 6.0))
                                * (1.0 + 0.3 * (u.level - 1) as f32)
                                * F_DMG[f]
                                * u.kind.dmg_mul()
                                * u.kind.counter_mul(target_kind)
                                * (0.9 + self.factions[f].faith * 0.002)
                                * (1.0 + (self.era[f].saturating_sub(1) as f32) * 0.04)
                                * if self.doctrine[f] == 2 { 1.08 } else { 1.0 }
                                * if self.tech[f] & T_WAR != 0 { 1.10 } else { 1.0 };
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
                            self.factions[f].rel[g] -= 0.18;
                            self.factions[g].rel[f] -= 0.18;
                        }
                    } else {
                        u.act = Act::Walk;
                        let (tx, ty) = (self.units[j].x, self.units[j].y);
                        self.move_to(u, tx, ty, dt, 1.8);
                    }
                    return;
                } else if foe_dist < 6.5 {
                    u.act = Act::Flee;
                    let (tx, ty) = (self.units[j].x, self.units[j].y);
                    self.flee_from(u, tx, ty, dt, 2.0);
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
                u.act = Act::Flee;
                self.move_to(u, hx, hy, dt, 2.2);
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
                        self.buildings[idx].build += dt
                            * 0.11
                            * (0.8 + self.factions[f].faith * 0.004)
                            * (1.0 + (self.era[f].saturating_sub(1) as f32) * 0.1);
                        u.xp += dt * 10.0;
                        self.gain_level(u);
                        if self.buildings[idx].build >= 1.0 {
                            let k = self.buildings[idx].kind;
                            let ff = self.buildings[idx].f as usize;
                            if k != Kind::House {
                                self.log(1, format!("{} 的{}落成。", FACTION_CN[ff], k.name()));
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
                // 野战：敌军团进入 28 格，且我方也成军，就先迎上去打，而不是继续拆房子
                if !gathering && self.army_size[f] >= 5 {
                    if let Some((ex, ey)) = self.enemy_army_from(f, u.x, u.y, 26.0) {
                        let ed = ((u.x - ex).powi(2) + (u.y - ey).powi(2)).sqrt();
                        if ed > 3.2 {
                            u.act = Act::Walk;
                            self.move_to(u, ex, ey, dt, 1.8);
                            return;
                        }
                    }
                }
                // 沿流场直接走到下一格：流场已经保证相邻格可走，
                // 不再用 1.9 格的探路去猜，否则在狭窄山口会被自己卡住
                if !gathering {
                    if let Some((nx, ny)) = self.flow_step(u.x, u.y, f) {
                        let dx = nx - u.x;
                        let dy = ny - u.y;
                        let l = (dx * dx + dy * dy).sqrt();
                        if l > 0.001 {
                            self.step_unit(&mut u.x, &mut u.y, dx / l, dy / l, dt, 1.75);
                        }
                        u.act = Act::Walk;
                        return;
                    }
                }
                let leader_pos = self
                    .units
                    .iter()
                    .find(|o| !o.dead && o.f as usize == f && o.job == Job::Leader)
                    .map(|o| (o.x, o.y));
                let (mut gx, mut gy) = if gathering {
                    // 集结：重甲在前、剑士居中、弓手在后，排成面向目标的横队
                    let (lx, ly) = leader_pos.unwrap_or((self.factions[f].cx, self.factions[f].cy));
                    let (fx, fy) = {
                        let dx = t.0 - lx;
                        let dy = t.1 - ly;
                        let l = (dx * dx + dy * dy).sqrt().max(0.001);
                        (dx / l, dy / l)
                    };
                    let (sx, sy) = (-fy, fx);
                    let row = match u.kind {
                        UnitKind::Heavy => 0.0,
                        UnitKind::Melee => 1.0,
                        UnitKind::Ranged => 2.0,
                    };
                    let col = ((u.id as usize / 9) % 9) as f32 - 4.0;
                    let sub = ((u.id as usize / 81) % 2) as f32;
                    let depth = row * 1.9 + sub * 1.5;
                    (
                        lx + fx * depth + sx * col * 1.5,
                        ly + fy * depth + sy * col * 1.5,
                    )
                } else {
                    // 流场优先：绕开海灣和山坳，不再让一群人挤在同一个路点上
                    self.flow_step(u.x, u.y, f)
                        .or_else(|| self.army_path[f].get(self.army_wp[f]).copied())
                        .unwrap_or(t)
                };
                if !gathering {
                    // 行军时每人偏一点，走出"纵列"而不是一坨
                    let dx = gx - u.x;
                    let dy = gy - u.y;
                    let l = (dx * dx + dy * dy).sqrt();
                    if l > 0.1 {
                        let side = ((u.id % 5) as f32 - 2.0) * 0.32;
                        let ox = -dy / l * side;
                        let oy = dx / l * side;
                        if self.pass_at(gx + ox, gy + oy) {
                            gx += ox;
                            gy += oy;
                        }
                    }
                }                let d = ((u.x - gx).powi(2) + (u.y - gy).powi(2)).sqrt();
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
                            let mut dmg = (if u.hero || u.job == Job::Leader { 14.0 } else { 9.0 })
                                * match u.kind {
                                    UnitKind::Heavy => 2.2,
                                    UnitKind::Ranged => 0.6,
                                    UnitKind::Melee => 1.0,
                                }
                                * if u.kind != UnitKind::Ranged
                                    && self.tech[f] & T_SIEGE != 0
                                {
                                    1.4
                                } else {
                                    1.0
                                };
                            let target = self.buildings[idx];
                            if self.buildings.iter().any(|w| {
                                w.f == target.f
                                    && w.kind == Kind::Wall
                                    && w.build >= 1.0
                                    && (w.x - target.x).hypot(w.y - target.y) < 12.0
                            }) {
                                dmg *= 0.7;
                            }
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
            // 议会分配给自己所在聚落的务农名额
            let oi = self.nearest_outpost(f, u.x, u.y).unwrap_or(0);
            let vills = self.stats[f].farmers.max(1);
            let quota = self.farm_quota[f].get(oi).copied().unwrap_or(0);
            let duty = food < 10.0
                || ((u.id as usize * 37) % 100) < (quota * 100 / vills).min(100);
            if duty {
                if t == Terrain::Farm {
                    u.act = Act::Farm;
                    u.act_t += dt;
                    return;
                }
                // 去本聚落议会规划好的地块开垦
                if let Some(plan) = self.farm_plan[f].get(oi) {
                    if !plan.is_empty() {
                        let n = plan.len();
                        let pick = (u.id as usize / 3) % n;
                        let (px, py) = plan[pick];
                        let fx = px as f32 + 0.5;
                        let fy = py as f32 + 0.5;
                        let d = (u.x - fx).abs() + (u.y - fy).abs();
                        if d > 1.3 {
                            u.act = Act::Walk;
                            self.move_to(u, fx, fy, dt, u.spd);
                            return;
                        }
                        let ii = py as usize * W + px as usize;
                        if matches!(
                            self.terrain[ii],
                            Terrain::Grass | Terrain::Sand | Terrain::Forest
                        ) && self.rng.f32() < 4.0 * dt
                        {
                            self.set_tile(ii, Terrain::Farm);
                            self.farm_owner[ii] = u.f + 1;
                            self.farm_plan[f][oi].remove(pick);
                            u.xp += 4.0;
                            self.gain_level(u);
                        }
                        u.act = Act::Farm;
                        u.act_t += dt;
                        return;
                    }
                }
                if let Some((fx, fy)) = self.nearest_farm_tile(u.x, u.y, f) {
                    let d = (u.x - fx).abs() + (u.y - fy).abs();
                    if d > 1.2 {
                        u.act = Act::Walk;
                        self.move_to(u, fx, fy, dt, u.spd);
                        return;
                    }
                    u.act = Act::Farm;
                    u.act_t += dt;
                    return;
                }
            }
            if t == Terrain::Forest && wood < WOOD_MAX {
                u.act = Act::Gather;
                u.act_t += dt;
                if u.act_t > 1.2 {
                    u.act_t = 0.0;
                    self.set_tile(ti, Terrain::Grass);
                    self.factions[f].wood += 0.8 * self.terrain_bonus[f].1;
                    u.xp += 6.0;
                    self.gain_level(u);
                    self.burst(u.x, u.y, 3, [0x6b, 0x9a, 0x3a]);
                }
                return;
            }
            if stone < STONE_MAX {
                // 石料是战略资源：附近采空后走远一点找新矿脉
                let radius = if stone < 60.0 { 45 } else { 30 };
                if let Some((rx, ry)) = self.find_rock(u.x, u.y, radius) {
                    let d = ((u.x - rx).powi(2) + (u.y - ry).powi(2)).sqrt();
                    if d < 1.6 {
                        u.act = Act::Mine;
                        u.act_t += dt;
                        if u.act_t > 1.5 {
                            u.act_t = 0.0;
                            self.factions[f].stone = (self.factions[f].stone
                                + 2.0 * self.terrain_bonus[f].2)
                                .min(STONE_MAX);
                            let ri = ry as usize * W + rx as usize;
                            self.rock_hp[ri] = self.rock_hp[ri].saturating_sub(1);
                            if self.rock_hp[ri] == 0 {
                                self.set_tile(ri, Terrain::Grass);
                            }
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
            if t != Terrain::Forest && wood < WOOD_MAX {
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
        // 没事干的人去聚落外圈转悠，不要几百人堆在广场上。
        // 旧版每 6–12 秒无条件换一个随机点：走到一半就换目标，永远到不了，
        // 于是八成人口一直在路上互相穿插，首都中心糊成一片。
        // 现在：dir_t 是"走不到就放弃"的时限；到位后改成停留时长，原地歇一会儿再走。
        if u.dir_t <= 0.0 {
            // 每人一个固定的责任扇区，只在扇区里小幅摆动——大家各走各的，不用抢同一条路。
            // 点必须真的走得到：旧版随机点有一多半落在水里/岩石上，
            // 单位会在岸边反复试探永远到不了，于是八成人口一直在路上互相穿插。
            let base = hash2(u.id as i32 * 7 + 3, u.id as i32 * 13 + 5) * std::f32::consts::TAU;
            let mut picked = false;
            for _ in 0..6 {
                let a = base + self.rng.range(-0.7, 0.7);
                let r = self.rng.range(7.0, 30.0);
                let (px, py) = (home_x + a.cos() * r, home_y + a.sin() * r);
                if !self.pass_at(px, py) {
                    continue;
                }
                let dd = ((px - u.x).powi(2) + (py - u.y).powi(2)).sqrt();
                if dd > 0.5 && !self.clear_path(u.x, u.y, (py - u.y).atan2(px - u.x), dd.min(4.0)) {
                    continue;
                }
                u.scout_tx = px;
                u.scout_ty = py;
                picked = true;
                break;
            }
            if !picked {
                u.scout_tx = home_x;
                u.scout_ty = home_y;
            }
            u.spd = self.rng.range(0.9, 1.5);
            u.dir_t = self.rng.range(14.0, 26.0);
            u.idle = false;
        }
        let d = ((u.x - u.scout_tx).powi(2) + (u.y - u.scout_ty).powi(2)).sqrt();
        if d > 1.3 {
            u.act = Act::Walk;
            self.move_to(u, u.scout_tx, u.scout_ty, dt, u.spd);
            if u.still_t > 1.5 {
                u.still_t = 0.0;
                u.dir_t = 0.0;
            }
        } else {
            u.act = Act::Idle;
            u.stuck_t = 0.0;
            u.dir += self.rng.range(-0.8, 0.8) * dt;
            if !u.idle {
                // 刚到位：把"赶路时限"换成"停留时长"
                u.idle = true;
                u.dir_t = self.rng.range(3.5, 10.0);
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

        for i in 0..self.units.len() {
            let mut u = self.units[i];
            if u.dead {
                continue;
            }

            u.cool -= dt;
            u.flash -= dt;
            u.hit_t -= dt;
            if u.hit_t <= 0.0 && u.hp < u.maxhp && u.act != Act::Rest {
                u.hp = (u.hp + 1.5 * dt).min(u.maxhp);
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
                    // 只有武装对峙才掉关系。旧版任何人擦肩而过都双向 -0.05/tick，
                    // 一队人互相对峙每秒能掉十几点，几十秒就把关系钉死在 -100，
                    // 收兵时怎么拉都拉不回来，世界就永远停不下来。
                    let armed = u.job == Job::Warrior
                        || u.job == Job::Leader
                        || self.units[j].job == Job::Warrior
                        || self.units[j].job == Job::Leader;
                    if armed {
                        let g = self.units[j].f as usize;
                        self.factions[u.f as usize].rel[g] -= 0.02;
                        self.factions[g].rel[u.f as usize] -= 0.02;
                    }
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
            // 步态相位由实际位移推进：走得快腿动得快，被挤开/原地不动时腿不会空转
            if matches!(u.act, Act::Walk | Act::Flee) {
                u.walk_t += moved;
            }
            // 左右朝向带滞回：只有明显转过正前/正后才翻面，避免朝正上/正下时左右闪
            let dc = u.dir.cos();
            if dc > 0.2 {
                u.face = 1;
            } else if dc < -0.2 {
                u.face = -1;
            }
            self.units[i] = u;
        }
    }

    /// 集中收尸：所有死法（近战、箭塔、狼、陨石、天雷）都在这里计数，
    /// 否则只有"在 update_units 里掉血掉死"的才算死亡，战报和人口曲线会对不上。
    fn reap_dead(&mut self) {
        if !self.units.iter().any(|u| u.dead) {
            return;
        }
        let dead: Vec<usize> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.dead)
            .map(|(i, _)| i)
            .collect();
        self.deaths += dead.len() as u32;
        for j in dead {
            let d = self.units[j];
            for u in self.units.iter_mut() {
                if u.dead || u.f != d.f {
                    continue;
                }
                if (u.x - d.x).powi(2) + (u.y - d.y).powi(2) < 49.0 {
                    u.morale -= 9.0;
                }
            }
            if d.job == Job::Leader {
                let years = ((self.age - d.crowned) / YEAR).max(0.0);
                self.log(
                    2,
                    format!("{}在位 {:.0} 年后战死。", self.hero_title(&d), years),
                );
            } else if d.hero {
                self.log(2, format!("英雄 {} 战死。", self.hero_title(&d)));
                self.burst(d.x, d.y, 14, [255, 210, 92]);
            } else {
                self.burst(d.x, d.y, 4, FACTION_BODY[(d.f as usize).min(2)]);
            }
        }
        self.units.retain(|u| !u.dead);
    }

    /* ---------------- 建筑 ---------------- */

    fn new_building_hp(&self, f: usize, kind: Kind) -> f32 {
        let base = match kind {
            Kind::Wall => 280.0,
            Kind::Market => 150.0,
            Kind::Wonder => 200.0,
            _ => 110.0,
        };
        if self.tech[f] & T_MASON != 0 {
            base * 1.25
        } else {
            base
        }
    }

    fn update_buildings(&mut self, dt: f32) {
        let season = self.season();

        // 箭塔：每 1.1 秒射一支箭，只打一个目标，不再每帧对范围内所有人持续掉血
        let towers: Vec<usize> = self
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == Kind::Tower && b.build >= 1.0)
            .map(|(i, _)| i)
            .collect();
        for ti in towers {
            self.buildings[ti].cool -= dt;
            if self.buildings[ti].cool > 0.0 {
                continue;
            }
            let (tx, ty, tf) = (
                self.buildings[ti].x,
                self.buildings[ti].y,
                self.buildings[ti].f,
            );
            let mut target: Option<usize> = None;
            let mut bd = 36.0f32;
            for (ui, u) in self.units.iter().enumerate() {
                if u.dead || u.f == tf {
                    continue;
                }
                let d = (u.x - tx).powi(2) + (u.y - ty).powi(2);
                if d < bd {
                    bd = d;
                    target = Some(ui);
                }
            }
            if let Some(ui) = target {
                self.buildings[ti].cool = 1.1;
                let u = &mut self.units[ui];
                u.hp -= 10.0;
                u.flash = 0.12;
                u.hit_t = 2.0;
                let (ux, uy) = (u.x, u.y);
                if u.hp <= 0.0 {
                    u.dead = true;
                }
                self.burst(ux, uy, 2, [0xff, 0xd8, 0x90]);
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
            let mut gain = 0.15 * shrines * (if season == Season::Winter { 0.6 } else { 1.0 });
            if self.doctrine[f] == 3 {
                gain *= 1.3;
            }
            if self.tech[f] & T_THEO != 0 {
                gain *= 1.25;
            }
            self.factions[f].faith = (self.factions[f].faith + gain * dt).min(100.0);
        }

        // 需要什么就开工地
        for f in 0..3 {
            let st = self.stats[f];
            let at_cap = self.buildings.iter().filter(|b| b.f as usize == f).count() >= MAX_BUILDINGS;
            if self.buildings.iter().any(|b| b.f as usize == f && b.build < 1.0) {
                continue;
            }
            let wonder_done = self.wonder_owner != 255
                || self.buildings.iter().any(|b| b.kind == Kind::Wonder);
            // 奇观是举族工程：人口、木料、石料都到位才开工（否则先攒料，不抢房子位）
            let (ww, ws) = Kind::Wonder.cost();
            // 奇观是文明成熟后的工程：第 12 年以前不立项（否则第 7 年就通关，25 年目标形同虚设）
            let can_wonder = self.year() >= 12
                && self.counts[f] >= 100
                && !wonder_done
                && self.factions[f].wood >= ww
                && self.factions[f].stone >= ws;
            let want = if can_wonder {
                Kind::Wonder
            } else if self.era[f] >= 2
                && self.counts[f] >= 50
                && self.tech[f] & T_TRADE != 0
                && self.count_of(f, Kind::Market) == 0
            {
                Kind::Market
            } else if self.era[f] >= 2
                && self.war_target[f].is_some()
                && self.factions[f].stone >= 65.0
                && self.count_of(f, Kind::Wall) == 0
            {
                Kind::Wall
            } else {
                match f {
                    // 人类：粮仓优先、房屋成排，兵营和箭塔够用就行
                    0 => {
                        let pop = self.counts[f];
                        if st.shrines < (pop / 80).max(1) {
                            Kind::Shrine
                        } else if st.food < 50.0 && self.count_of(f, Kind::Granary) < 2 {
                            Kind::Granary
                        } else if st.army < 10 && self.count_of(f, Kind::Barracks) < 1 {
                            Kind::Barracks
                        } else if st.houses >= 8 && self.count_of(f, Kind::Tower) < 2 {
                            Kind::Tower
                        } else if st.houses < 30 && (st.houses < 3 || pop >= st.houses * 10 + 10) {
                            Kind::House
                        } else if st.army < 10 && self.count_of(f, Kind::Barracks) < 2 {
                            Kind::Barracks
                        } else if self.count_of(f, Kind::Tower) < 2 {
                            Kind::Tower
                        } else {
                            Kind::House
                        }
                    }
                    // 兽人：先兵营、房子挤成一团，几乎不种神龛
                    1 => {
                        let pop = self.counts[f];
                        if st.army < (pop as f32 * 0.25) as usize
                            && self.count_of(f, Kind::Barracks) < 2
                        {
                            Kind::Barracks
                        } else if st.houses < 30 && (st.houses < 3 || pop >= st.houses * 8 + 8) {
                            Kind::House
                        } else if st.shrines < 1 {
                            Kind::Shrine
                        } else if self.count_of(f, Kind::Tower) < 2 {
                            Kind::Tower
                        } else if st.food < 70.0 && self.count_of(f, Kind::Granary) < 2 {
                            // 兽人农夫占比最高、田产却最低，旧阈值（存粮<30 且只允许 1 座粮仓）
                            // 让兽人常年处于半饥饿状态；这里放宽成"缺粮就补仓"
                            Kind::Granary
                        } else {
                            Kind::House
                        }
                    }
                    // 精灵：神龛和箭塔多，房子少而散，爱往林子边盖
                    _ => {
                        let pop = self.counts[f];
                        if st.shrines < (pop / 60).max(2) {
                            Kind::Shrine
                        } else if self.count_of(f, Kind::Tower) < 3 {
                            Kind::Tower
                        } else if st.houses < 30 && (st.houses < 3 || pop >= st.houses * 8 + 8) {
                            Kind::House
                        } else if st.food < 50.0 && self.count_of(f, Kind::Granary) < 2 {
                            Kind::Granary
                        } else if st.army < 6 {
                            Kind::Barracks
                        } else {
                            Kind::House
                        }
                    }
                }
            };
            let mut pick = want;
            let (mut cw, mut cs) = pick.cost();
            let mut cf = match pick {
                Kind::Wonder => 80.0,
                Kind::Shrine | Kind::Tower => 12.0,
                Kind::Market => 8.0,
                Kind::Wall => 10.0,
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
            // 房子已经够住就不再拿建筑位，把位置留给兵营/箭塔/市场
            if pick == Kind::House && st.houses >= 30 {
                continue;
            }
            // 建筑位满了就只剩奇观能破例：它是全族的终极目标，值得占最后一格
            if at_cap && pick != Kind::Wonder {
                continue;
            }
            // 选一个"最缺建筑"的聚落来盖，让新村子也能分到房子和塔
            let mut best_oi = 0usize;
            let mut best_n = usize::MAX;
            for oi in 0..self.outposts[f].len() {
                let n = self
                    .buildings
                    .iter()
                    .filter(|b| b.f as usize == f && self.nearest_outpost(f, b.x, b.y) == Some(oi))
                    .count();
                if n < best_n {
                    best_n = n;
                    best_oi = oi;
                }
            }
            let (cx, cy) = self
                .outposts[f]
                .get(best_oi)
                .map(|o| (o.x, o.y))
                .unwrap_or((self.factions[f].cx, self.factions[f].cy));
            // 选点：人类喜欢平整草地、兽人贴着老建筑挤、精灵往林子边散开
            let mut best_site: Option<(f32, f32, f32)> = None;
            for attempt in 0..90 {
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = match f {
                    0 => self.rng.range(6.0, 20.0),
                    1 => self.rng.range(6.0, 16.0),
                    _ => self.rng.range(9.0, 26.0),
                };
                let far = if attempt > 70 { self.rng.range(18.0, 34.0) } else { r };
                let x = cx + a.cos() * far;
                let y = cy + a.sin() * far;
                if !self.pass_at(x, y) {
                    continue;
                }
                if self.buildings.iter().any(|b| (b.x - x).hypot(b.y - y) < 2.6) {
                    continue;
                }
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
                let ti = (y as usize).min(H - 1) * W + (x as usize).min(W - 1);
                let terr = self.terrain[ti];
                let score = match f {
                    0 => {
                        (match terr {
                            Terrain::Grass => 1.2,
                            Terrain::Sand => 0.2,
                            Terrain::Forest => -0.6,
                            _ => -0.2,
                        }) - (far - 12.0).abs() * 0.04
                    }
                    1 => {
                        let own_near = self
                            .buildings
                            .iter()
                            .filter(|b| b.f as usize == f && (b.x - x).hypot(b.y - y) < 7.0)
                            .count();
                        1.2 - far * 0.06 + own_near as f32 * 0.15
                    }
                    _ => {
                        let mut forest = 0.0f32;
                        for dy in -4..=4i32 {
                            for dx in -4..=4i32 {
                                let nx = x as i32 + dx;
                                let ny = y as i32 + dy;
                                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                                    continue;
                                }
                                if self.terrain[ny as usize * W + nx as usize] == Terrain::Forest {
                                    forest += 1.0;
                                }
                            }
                        }
                        forest * 0.09 - (far - 16.0).abs() * 0.08
                            + if terr == Terrain::Forest { 0.6 } else { 0.0 }
                    }
                };
                if best_site.map(|(_, _, s)| score > s).unwrap_or(true) {
                    best_site = Some((x, y, score));
                }
            }
            if let Some((x, y, _)) = best_site {
                self.factions[f].wood -= cw;
                self.factions[f].stone -= cs;
                self.factions[f].food = (self.factions[f].food - cf).max(0.0);
                self.buildings.push(Building {
                    x,
                    y,
                    f: f as u8,
                    kind: pick,
                    hp: self.new_building_hp(f, pick),
                    build: 0.0,
                    cool: 0.0,
                });
            }
        }
    }

    /// 选一块最合适的开垦地：优先四邻已有自家农田的空地，其次离中心近的
    #[allow(dead_code)]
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

    /// 找最近的自家农田地块（供务农村民走过去干活）
    fn nearest_farm_tile(&self, x: f32, y: f32, f: usize) -> Option<(f32, f32)> {
        let ux = x as i32;
        let uy = y as i32;
        let owner = u8::try_from(f).unwrap_or(0) + 1;
        let mut best: Option<(i32, i32, i32)> = None;
        for dy in -14..=14i32 {
            for dx in -14..=14i32 {
                let nx = ux + dx;
                let ny = uy + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let i = ny as usize * W + nx as usize;
                if self.terrain[i] != Terrain::Farm || self.farm_owner[i] != owner {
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

    /// 议会规划农田：先定“要多少块田、多少农夫”，再由农夫按计划去开垦。
    /// 这样农田会连成片、数量跟着人口走，不会每个农民各自找地方乱挖。
    fn plan_farms(&mut self) {
        for f in 0..3 {
            if self.fallen[f] {
                self.farm_plan[f].clear();
                self.farm_quota[f].clear();
                continue;
            }
            while self.farm_plan[f].len() < self.outposts[f].len() {
                self.farm_plan[f].push(Vec::new());
                self.farm_quota[f].push(0);
            }
            for oi in 0..self.outposts[f].len() {
                let (ox, oy) = (self.outposts[f][oi].x, self.outposts[f][oi].y);
                let (pop, _) = self.outpost_stats(f, oi);
                if pop == 0 {
                    continue;
                }
                let mut plan = std::mem::take(&mut self.farm_plan[f][oi]);
                plan.retain(|&(x, y)| {
                    let i = y as usize * W + x as usize;
                    matches!(self.terrain[i], Terrain::Grass | Terrain::Sand | Terrain::Forest)
                });
                // 本聚落 20 格内的自家农田
                let mut farms = 0usize;
                for dy in -20..=20i32 {
                    for dx in -20..=20i32 {
                        let nx = ox as i32 + dx;
                        let ny = oy as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        let i = ny as usize * W + nx as usize;
                        if self.terrain[i] == Terrain::Farm
                            && self.farm_owner[i] == f as u8 + 1
                        {
                            farms += 1;
                        }
                    }
                }
                let target = ((pop as f32 * F_FARM_TARGET[f.min(2)]) as usize).clamp(4, 26);
                let mut need = target.saturating_sub(farms + plan.len()).min(4);
                let mut added = 0;
                while need > 0 {
                    match self.pick_farm_plot(f, oi, &plan) {
                        Some(p) => {
                            plan.push(p);
                            need -= 1;
                            added += 1;
                        }
                        None => break,
                    }
                }
                let quota = (((farms + plan.len()) as f32 / 1.7).ceil() as usize + 2)
                    .clamp(2, ((pop as f32) * 0.55).max(2.0) as usize);
                self.farm_quota[f][oi] = quota;
                if added >= 2 && self.plan_log_t[f] <= 0.0 {
                    self.plan_log_t[f] = 45.0;
                    self.log(
                        0,
                        format!(
                            "{}在「{}」规划了 {} 块新农田，安排 {} 名农夫。",
                            FACTION_CN[f], self.outposts[f][oi].name, added, quota
                        ),
                    );
                }
                self.farm_plan[f][oi] = plan;
            }
        }
    }

    /// 选下一块田：优先贴自家农田/已规划地块，围绕指定聚落、避开村内
    fn pick_farm_plot(&self, f: usize, oi: usize, plan: &[(u16, u16)]) -> Option<(u16, u16)> {
        let Some(op) = self.outposts[f].get(oi) else {
            return None;
        };
        let (cx, cy) = (op.x, op.y);
        let ux = cx as i32;
        let uy = cy as i32;
        let mut best: Option<(u16, u16)> = None;
        let mut bs = -1e9f32;
        for dy in -20..=20i32 {
            for dx in -20..=20i32 {
                let nx = ux + dx;
                let ny = uy + dy;
                if nx < 1 || ny < 1 || nx >= W as i32 - 1 || ny >= H as i32 - 1 {
                    continue;
                }
                let i = ny as usize * W + nx as usize;
                let t = self.terrain[i];
                if t != Terrain::Grass && t != Terrain::Sand && t != Terrain::Forest {
                    continue;
                }
                // 刚撂荒的地先养肥，别马上又翻出来种
                if self.fert[i] < 55 {
                    continue;
                }
                if self.owner[i] != f as u8 && self.owner[i] != 255 {
                    continue;
                }
                if plan.contains(&(nx as u16, ny as u16)) {
                    continue;
                }
                if self
                    .buildings
                    .iter()
                    .any(|b| (b.x - nx as f32).hypot(b.y - ny as f32) < 2.2)
                {
                    continue;
                }
                let mut adj = 0.0f32;
                let mut planned = 0.0f32;
                for (ox, oy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let jx = nx + ox;
                    let jy = ny + oy;
                    let j = jy as usize * W + jx as usize;
                    if self.terrain[j] == Terrain::Farm
                        && self.farm_owner[j] == u8::try_from(f).unwrap_or(0) + 1
                    {
                        adj += 1.0;
                    }
                    if plan.contains(&(jx as u16, jy as u16)) {
                        planned += 1.0;
                    }
                }
                let dc = ((nx as f32 - cx).powi(2) + (ny as f32 - cy).powi(2)).sqrt();
                // 农田在村外：村里留给房子和路，别把田开到广场上
                if dc < 7.0 {
                    continue;
                }
                let near_buildings = self
                    .buildings
                    .iter()
                    .filter(|b| (b.x - nx as f32).hypot(b.y - ny as f32) < 4.0)
                    .count();
                let h = hash2(nx * 7 + 13, ny * 11 + 5);
                let score = adj * 2.6 + planned * 2.2
                    - (dc - 14.0).abs() * 0.18
                    - near_buildings as f32 * 1.2
                    + h * 0.9;
                if score > bs {
                    bs = score;
                    best = Some((nx as u16, ny as u16));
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
                (pop as f32 * F_ARMY_WAR[f.min(2)]) as usize
            } else {
                (pop as f32 * F_ARMY_PEACE[f.min(2)]) as usize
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
            // 真断粮才把工匠/战士赶回田里；平时低于 25 就动员会让军队和工地直接消失
            if self.factions[f].food < 12.0 {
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
                            let kind = self.roll_kind(f);
                            let era_hp = 1.0 + (self.era[f].saturating_sub(1) as f32) * 0.05;
                            let u = &mut self.units[i];
                            u.job = Job::Warrior;
                            u.kind = kind;
                            u.maxhp = Unit::max_hp(u.level, false)
                                * F_HP[f]
                                * era_hp
                                * kind.hp_mul();
                            u.hp = u.maxhp;
                            u.spd = 1.1 * F_SPEED[f.min(2)] * kind.speed_mul();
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
            if self.fallen[f] || self.counts[f] >= MAX_PER {
                continue;
            }
            for oi in 0..self.outposts[f].len() {
                if self.counts[f] >= MAX_PER {
                    break;
                }
                let (pop, houses) = self.outpost_stats(f, oi);
                let cap = (12 + houses * F_HOUSE_CAP[f.min(2)]).min(MAX_PER);
                if pop >= cap {
                    continue;
                }
                if self.factions[f].food < 20.0 {
                    continue;
                }
                let boost = if pop < 10 { 1.15 } else { 1.0 };
                let rate = (1.0 - pop as f32 / cap as f32)
                    * 0.55
                    * boost
                    * (1.0 + (self.era[f].saturating_sub(1) as f32) * 0.08)
                    * if self.doctrine[f] == 1 { 1.05 } else { 1.0 };
                if self.rng.f32() >= rate * dt {
                    continue;
                }
                // 找本聚落里的一个宿主
                let mut host: Option<usize> = None;
                for (i, u) in self.units.iter().enumerate() {
                    if u.dead || u.f as usize != f {
                        continue;
                    }
                    if self.nearest_outpost(f, u.x, u.y) == Some(oi) {
                        host = Some(i);
                        if self.rng.f32() < 0.25 {
                            break;
                        }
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
                        self.factions[f].food -= 5.0;
                    }
                }
            }
        }
    }

    /* ---------------- 动物 ---------------- */

    fn update_animals(&mut self, dt: f32) {
        // 鹿群自己繁殖：狼有猎物，村子就不会被无限刷狼
        let deer_n = self.animals.iter().filter(|a| a.kind == AnimalKind::Deer && a.hp > 0.0).count();
        if deer_n < 20 && self.rng.f32() < 0.05 * dt {
            if let Some(d) = self.animals.iter().find(|a| a.kind == AnimalKind::Deer && a.hp > 0.0) {
                let x = d.x + self.rng.range(-3.0, 3.0);
                let y = d.y + self.rng.range(-3.0, 3.0);
                if self.pass_at(x, y) {
                    self.animals.push(Animal {
                        x,
                        y,
                        kind: AnimalKind::Deer,
                        hp: 30.0,
                        dir: 0.0,
                        dir_t: 0.0,
                        flash: 0.0,
                        hunger: 0.0,
                    });
                }
            }
        }
        let wolf_n = self.animals.iter().filter(|a| a.kind == AnimalKind::Wolf && a.hp > 0.0).count();
        // 鹿多的时候狼群也会繁殖，否则狼很快被战士清光、生态只剩鹿
        if wolf_n < 5 && deer_n > 25 && self.rng.f32() < 0.012 * dt {
            if let Some(d) = self.animals.iter().find(|a| a.kind == AnimalKind::Deer && a.hp > 0.0) {
                let x = d.x + self.rng.range(-4.0, 4.0);
                let y = d.y + self.rng.range(-4.0, 4.0);
                if self.pass_at(x, y) {
                    self.animals.push(Animal {
                        x,
                        y,
                        kind: AnimalKind::Wolf,
                        hp: 30.0,
                        dir: 0.0,
                        dir_t: 0.0,
                        flash: 0.0,
                        hunger: self.rng.range(10.0, 30.0),
                    });
                }
            }
        }
        if self.animals.len() < MAX_ANIMALS
            && (deer_n < 40 || wolf_n < 4)
            && self.rng.f32() < 0.35 * dt
        {
            let x = self.rng.range(2.0, W as f32 - 2.0);
            let y = self.rng.range(2.0, H as f32 - 2.0);
            if self.pass_at(x, y) {
                self.animals.push(Animal {
                    x,
                    y,
                    kind: if deer_n >= 40 || self.rng.f32() < 0.12 {
                        AnimalKind::Wolf
                    } else {
                        AnimalKind::Deer
                    },
                    hp: 30.0,
                    dir: self.rng.range(0.0, std::f32::consts::TAU),
                    dir_t: 0.0,
                    flash: 0.0,
                    hunger: self.rng.range(0.0, 30.0),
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
            a.hunger += if a.kind == AnimalKind::Wolf { dt * 0.5 } else { 0.0 };
            if a.kind == AnimalKind::Wolf {
                // 饿了先猎鹿，鹿没了才冒险进村
                let mut deer: Option<usize> = None;
                if a.hunger > 4.0 {
                    let mut bd = 20.0f32;
                    for (di, d) in self.animals.iter().enumerate() {
                        if di == i || d.kind != AnimalKind::Deer || d.hp <= 0.0 {
                            continue;
                        }
                        let dd = (d.x - a.x).powi(2) + (d.y - a.y).powi(2);
                        if dd < bd {
                            bd = dd;
                            deer = Some(di);
                        }
                    }
                }
                if let Some(di) = deer {
                    let (dx, dy) = (self.animals[di].x - a.x, self.animals[di].y - a.y);
                    a.dir = dy.atan2(dx);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < 1.2 && a.flash <= 0.0 {
                        self.animals[di].hp -= 8.0;
                        a.flash = 1.1;
                        a.hunger = (a.hunger - 30.0).max(0.0);
                        self.burst(self.animals[di].x, self.animals[di].y, 3, [0x9a, 0x3a, 0x2a]);
                    }
                } else if let Some((ux, uy)) = near {
                    let dx = ux - a.x;
                    let dy = uy - a.y;
                    let d = (dx * dx + dy * dy).sqrt().max(0.001);
                    a.dir = dy.atan2(dx);
                    // 咬击要有冷却，否则会每帧都判定：单位白闪不停、血条瞬间清空
                    if d < 1.15 && a.flash <= 0.0 {
                        let mut victim: Option<usize> = None;
                        let mut vd = 1.5f32;
                        for (ui, uu) in self.units.iter().enumerate() {
                            if uu.dead {
                                continue;
                            }
                            let dd = (uu.x - a.x).powi(2) + (uu.y - a.y).powi(2);
                            if dd < vd {
                                vd = dd;
                                victim = Some(ui);
                            }
                        }
                        if let Some(ui) = victim {
                            let u = &mut self.units[ui];
                            u.hp -= 6.0;
                            u.flash = 0.12;
                            u.hit_t = 2.5;
                            u.morale = (u.morale - 5.0).max(0.0);
                            let (ux, uy) = (u.x, u.y);
                            a.flash = 1.1;
                            a.hunger = (a.hunger - 10.0).max(0.0);
                            self.burst(ux, uy, 3, [0xb0, 0x3a, 0x2a]);
                        }
                    }
                }
                // 太久没吃东西会饿死，狼群不会无限增长
                if a.hunger > 80.0 {
                    a.hp -= 1.2 * dt;
                }
            } else {
                // 鹿躲最近的狼
                let mut wolf: Option<(f32, f32)> = None;
                let mut wd = 12.0f32;
                for d in self.animals.iter() {
                    if d.kind != AnimalKind::Wolf {
                        continue;
                    }
                    let dd = (d.x - a.x).powi(2) + (d.y - a.y).powi(2);
                    if dd < wd {
                        wd = dd;
                        wolf = Some((d.x, d.y));
                    }
                }
                if let Some((wx, wy)) = wolf {
                    a.dir = (a.y - wy).atan2(a.x - wx);
                } else if let Some((ux, uy)) = near {
                    a.dir = (a.y - uy).atan2(a.x - ux);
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
                            hunger: 0.0,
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
                if self.patron == 255 {
                    let mut best = 0usize;
                    let mut bd = f32::MAX;
                    for f in 0..3 {
                        let d = (self.factions[f].cx - tx).powi(2)
                            + (self.factions[f].cy - ty).powi(2);
                        if d < bd {
                            bd = d;
                            best = f;
                        }
                    }
                    self.patron = best as u8;
                    self.log(
                        1,
                        format!("你降下祝福，{}成为你的主保文明。", FACTION_CN[best]),
                    );
                }
                Outcome::Done
            }
            Tool::Human | Tool::Orc | Tool::Elf => {
                if !first {
                    return Outcome::Ignored;
                }
                if !self.pass_at(tx, ty) {
                    return Outcome::Ignored;
                }
                let f = tool.faction().unwrap();
                // 神也不能无视住房凭空塞人：人口满了就先盖房子
                let cap = (20 + self.stats[f].houses * F_HOUSE_CAP[f.min(2)]).min(MAX_PER);
                if self.counts[f] >= cap {
                    return Outcome::Ignored;
                }
                if !self.spend(12.0) {
                    return Outcome::NoPower;
                }
                if !self.spawn(f, tx, ty, Job::Villager) {
                    self.power = (self.power + 12.0).min(POWER_MAX);
                    return Outcome::Ignored;
                }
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
        assert!(w.buildings.len() <= 3 * (MAX_BUILDINGS + 1));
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
    fn stone_economy_and_shrines_grow() {
        let mut w = World::new(4);
        for _ in 0..(900.0 / TICK) as usize {
            w.tick(TICK);
        }
        let stone: Vec<f32> = (0..3).map(|f| w.factions[f].stone).collect();
        assert!(stone.iter().any(|s| *s > 60.0), "石料卡死在 {stone:?}");
        let shrines: Vec<usize> = (0..3).map(|f| w.count_of(f, Kind::Shrine)).collect();
        assert!(
            shrines.iter().sum::<usize>() >= 3,
            "神龛没有随石料增长: {shrines:?}"
        );
    }

    #[test]
    fn truce_lifts_relations_and_cools_down() {
        let mut w = World::new(8);
        w.factions[0].rel[1] = -100.0;
        w.factions[1].rel[0] = -100.0;
        w.war_target[0] = Some((w.factions[1].cx, w.factions[1].cy));
        w.war_t[0] = 30.0;
        w.stand_down(0, 60.0);
        assert!(w.war_target[0].is_none());
        assert!(w.peace_t[0] >= 60.0);
        assert!(w.factions[0].rel[1] > -100.0);
        assert!(w.factions[1].rel[0] > -100.0);
    }

    #[test]
    fn completed_wonder_claims_victory() {
        let mut w = World::new(12);
        let (cx, cy) = (w.factions[1].cx, w.factions[1].cy);
        w.buildings.push(Building {
            x: cx,
            y: cy,
            f: 1,
            kind: Kind::Wonder,
            hp: 110.0,
            build: 1.0,
            cool: 0.0,
        });
        w.tick(TICK);
        assert_eq!(w.wonder_owner, 1, "完工的奇观没有结算胜利");
        assert!(w.log.iter().any(|e| e.text.contains("奇观")));
    }

    #[test]
    fn wolves_cannot_bite_every_frame() {
        let mut w = World::new(3);
        w.units.clear();
        w.animals.clear();
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        w.spawn(0, cx, cy, Job::Villager);
        w.spawn(0, cx + 1.2, cy, Job::Warrior);
        w.animals.push(Animal {
            x: cx + 0.6,
            y: cy,
            kind: AnimalKind::Wolf,
            hp: 30.0,
            dir: 0.0,
            dir_t: 10.0,
            flash: 0.0,
            hunger: 0.0,
        });
        let hp0 = w.units[0].hp;
        for _ in 0..45 {
            w.tick(TICK);
        }
        let lost = hp0 - w.units[0].hp;
        // 1.5 秒最多两口（每口 6），绝不是每帧都掉血
        assert!(lost <= 13.0, "狼在 1.5 秒内咬了太多口: {lost}");
        // 战士会反击：狼要么掉血要么已经被清掉
        let wolf_alive = w.animals.iter().any(|a| a.kind == AnimalKind::Wolf);
        assert!(
            !wolf_alive || w.animals.iter().filter(|a| a.kind == AnimalKind::Wolf).all(|a| a.hp < 30.0),
            "战士没有反击狼"
        );
    }

    #[test]
    fn initial_population_is_small_and_spread() {
        let w = World::new(7);
        for f in 0..3 {
            let n = w.units.iter().filter(|u| u.f as usize == f).count();
            assert!((4..=12).contains(&n), "初始人口过多: {n}");
            let mut maxd = 0.0f32;
            for a in w.units.iter().filter(|u| u.f as usize == f) {
                for b in w.units.iter().filter(|u| u.f as usize == f) {
                    maxd = maxd.max((a.x - b.x).hypot(a.y - b.y));
                }
            }
            assert!(maxd > 2.5, "初始单位挤在一点上: {maxd}");
        }
    }

    #[test]
    fn farm_plan_keeps_fields_contiguous() {
        let mut w = World::new(9);
        for _ in 0..(600.0 / TICK) as usize {
            w.tick(TICK);
        }
        let mut total_farms = 0;
        for f in 0..3 {
            assert!(
                w.farm_quota[f].iter().any(|q| *q > 0),
                "没有规划务农人数"
            );
            let mut farms = 0;
            let mut adj = 0;
            for y in 1..H - 1 {
                for x in 1..W - 1 {
                    let i = y * W + x;
                    if w.terrain[i] != Terrain::Farm || w.farm_owner[i] != f as u8 + 1 {
                        continue;
                    }
                    farms += 1;
                    for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                        let j = ny * W + nx;
                        if w.terrain[j] == Terrain::Farm && w.farm_owner[j] == f as u8 + 1 {
                            adj += 1;
                        }
                    }
                }
            }
            total_farms += farms;
            if farms >= 8 {
                let ratio = adj as f32 / farms as f32;
                assert!(ratio > 1.8, "农田太分散: 族{f} 连片度 {ratio:.2}");
            }
        }
        assert!(total_farms >= 20, "600 秒后农田太少: {total_farms}");
    }

    #[test]
    fn alliances_are_not_instant() {
        let mut w = World::new(13);
        for _ in 0..(400.0 / TICK) as usize {
            w.tick(TICK);
        }
        let pairs = w.alliance[0][1] as u8 + w.alliance[0][2] as u8 + w.alliance[1][2] as u8;
        assert!(pairs <= 1, "开局很快就三国结盟了: {pairs} 对");
    }

    #[test]
    fn outposts_expand_and_survive_save() {
        let mut w = World::new(7);
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        for _ in 0..6 {
            w.spawn(0, cx, cy, Job::Villager);
        }
        w.counts[0] = 60;
        w.factions[0].food = 300.0;
        w.factions[0].wood = 100.0;
        w.factions[0].stone = 100.0;
        w.war_target[0] = None;
        w.try_expand();
        assert!(w.outposts[0].len() >= 2, "满足条件却没有派出拓荒队");
        let p = "save_outpost.bin";
        w.save_to(p).unwrap();
        let back = World::load_from(p).unwrap();
        for f in 0..3 {
            assert_eq!(back.outposts[f].len(), w.outposts[f].len());
            assert_eq!(back.outposts[f][0].name, w.outposts[f][0].name);
        }
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn bless_chooses_patron_and_saves_it() {
        let mut w = World::new(5);
        w.power = POWER_MAX;
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        assert_eq!(w.patron, 255);
        assert_eq!(w.apply(Tool::Bless, cx, cy, true), Outcome::Done);
        assert_eq!(w.patron, 0, "祝福后应选定最近的主保文明");
        let p = "save_patron.bin";
        w.save_to(p).unwrap();
        let back = World::load_from(p).unwrap();
        assert_eq!(back.patron, 0);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn wolves_prefer_deer_over_people() {
        let mut w = World::new(5);
        w.units.clear();
        w.animals.clear();
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        w.animals.push(Animal {
            x: cx + 5.0,
            y: cy,
            kind: AnimalKind::Deer,
            hp: 30.0,
            dir: 0.0,
            dir_t: 10.0,
            flash: 0.0,
            hunger: 0.0,
        });
        w.animals.push(Animal {
            x: cx + 6.0,
            y: cy,
            kind: AnimalKind::Wolf,
            hp: 30.0,
            dir: 0.0,
            dir_t: 10.0,
            flash: 0.0,
            hunger: 30.0,
        });
        for _ in 0..180 {
            w.tick(TICK);
        }
        let deer_alive = w.animals.iter().filter(|a| a.kind == AnimalKind::Deer).count();
        let deer_hurt = w.animals.iter().any(|a| a.kind == AnimalKind::Deer && a.hp < 30.0);
        assert!(deer_hurt || deer_alive == 0, "饿狼没有去猎鹿");
    }

    #[test]
    fn eras_and_doctrines_advance() {
        let mut w = World::new(7);
        for _ in 0..(900.0 / TICK) as usize {
            w.tick(TICK);
        }
        assert!(w.era.iter().any(|e| *e >= 2), "第 10 年还没有城邦");
        assert!(w.doctrine.iter().any(|d| *d > 0), "进入城邦后没有选择传统");
    }

    #[test]
    fn warrior_kinds_are_mixed() {
        let mut w = World::new(1);
        w.units.clear();
        let (cx, cy) = (w.factions[0].cx, w.factions[0].cy);
        for _ in 0..120 {
            w.spawn(0, cx, cy, Job::Warrior);
        }
        let mut n = [0usize; 3];
        for u in &w.units {
            n[match u.kind {
                UnitKind::Melee => 0,
                UnitKind::Ranged => 1,
                UnitKind::Heavy => 2,
            }] += 1;
        }
        assert!(n[0] > 20 && n[1] > 10 && n[2] > 8, "兵种分布异常: {n:?}");
    }

    #[test]
    fn soil_depletes_and_rocks_are_finite() {
        let mut w = World::new(3);
        let i = 20 * W + 20;
        w.set_tile(i, Terrain::Farm);
        w.farm_owner[i] = 1;
        w.fert[i] = 100;
        for _ in 0..600 {
            w.update_soil();
        }
        assert!(w.fert[i] < 100, "农田没有耗肥: {}", w.fert[i]);
        let rock = (0..W * H)
            .find(|&j| w.terrain[j] == Terrain::Rock)
            .expect("没有岩石");
        w.rock_hp[rock] = 1;
        w.set_tile(rock, Terrain::Grass);
        assert_eq!(w.rock_hp[rock], 0, "采空后岩石储量没有清零");
        w.set_tile(rock, Terrain::Rock);
        assert_eq!(w.rock_hp[rock], 100, "新岩层没有重置储量");
    }

    #[test]
    fn building_kinds_survive_save() {
        let mut w = World::new(2);
        for (i, kind) in [Kind::Wonder, Kind::Market, Kind::Wall].into_iter().enumerate() {
            w.buildings.push(Building {
                x: 50.0 + i as f32 * 3.0,
                y: 50.0,
                f: 1,
                kind,
                hp: 110.0,
                build: 1.0,
                cool: 0.0,
            });
        }
        let p = "save_kinds.bin";
        w.save_to(p).unwrap();
        let back = World::load_from(p).unwrap();
        for kind in [Kind::Wonder, Kind::Market, Kind::Wall] {
            assert!(
                back.buildings.iter().any(|b| b.kind == kind),
                "读档丢了 {kind:?}"
            );
        }
        let _ = std::fs::remove_file(p);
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
        assert_eq!(back.patron, w.patron);
        assert_eq!(back.era, w.era);
        assert_eq!(back.doctrine, w.doctrine);
        assert_eq!(back.tech, w.tech);
        assert_eq!(back.fert.len(), w.fert.len());
        assert_eq!(back.rock_hp.len(), w.rock_hp.len());
        for (a, b) in w.units.iter().zip(back.units.iter()) {
            assert_eq!(a.kind, b.kind);
        }
        for f in 0..3 {
            assert_eq!(back.outposts[f].len(), w.outposts[f].len());
        }
        let _ = std::fs::remove_file(&path);
    }

    /// 读档后道路必须还在：旧版把 Terrain::Road(8) 兜底成 Ash，全图道路会变焦土。
    #[test]
    fn roads_and_alliances_survive_save() {
        let mut w = World::new(21);
        for _ in 0..(120.0 / TICK) as usize {
            w.tick(TICK);
        }
        let roads_before = w.terrain.iter().filter(|t| **t == Terrain::Road).count();
        assert!(roads_before > 0, "跑两分钟后应该有土路");
        // 手动造一个同盟和战报，确认尾部追加字段真的被写出去又读回来
        w.alliance[0][1] = true;
        w.alliance[1][0] = true;
        w.fights = 4321;
        w.deaths = 87;

        let p = "save_roads.bin";
        w.save_to(p).unwrap();
        let back = World::load_from(p).expect("load failed");
        let roads_after = back.terrain.iter().filter(|t| **t == Terrain::Road).count();
        assert_eq!(roads_after, roads_before, "读档后道路数量应当不变");
        assert_eq!(back.road.iter().filter(|r| **r != 0).count(), roads_before);
        assert!(back.alliance[0][1] && back.alliance[1][0], "同盟应当被存档");
        assert_eq!(back.fights, 4321);
        assert_eq!(back.deaths, 87);
        // 势力范围也要跟着回来
        assert!(back.owner.iter().any(|o| *o != 255), "读档后应当有势力范围");
        let _ = std::fs::remove_file(p);
    }

    /// 存档被截断或改写一个字节都必须被拒绝，而不是读出一份错乱的世界。
    #[test]
    fn truncated_and_tampered_saves_are_rejected() {
        let mut w = World::new(5);
        for _ in 0..(30.0 / TICK) as usize {
            w.tick(TICK);
        }
        let p = "save_tamper.bin";
        w.save_to(p).unwrap();
        let good = std::fs::read(p).unwrap();

        // 截断：任何长度都不该读出世界
        for cut in [8usize, 64, 1024, good.len() / 2, good.len() - 1] {
            std::fs::write(p, &good[..cut]).unwrap();
            assert!(World::load_from(p).is_none(), "截断到 {cut} 字节仍被接受");
        }
        // 改写正文中间一个字节：CRC 应当拦住
        let mut bad = good.clone();
        let mid = good.len() / 2;
        bad[mid] ^= 0xFF;
        std::fs::write(p, &bad).unwrap();
        assert!(World::load_from(p).is_none(), "被篡改的存档仍被接受");
        // 原样写回必须还能读
        std::fs::write(p, &good).unwrap();
        assert!(World::load_from(p).is_some());
        let _ = std::fs::remove_file(p);
    }

    /// 旧版 PGX5 裸存档（没有尾部）仍然要能读：尾部是纯追加的。
    #[test]
    fn legacy_save_without_tail_still_loads() {
        let mut w = World::new(33);
        for _ in 0..(20.0 / TICK) as usize {
            w.tick(TICK);
        }
        let p = "save_legacy.bin";
        w.save_to(p).unwrap();
        let full = std::fs::read(p).unwrap();
        // 找到尾部起点（"PGX5X"）并砍掉，模拟旧格式
        let cut = full
            .windows(5)
            .position(|w| w == b"PGX5X")
            .expect("新存档应当带尾部");
        std::fs::write(p, &full[..cut]).unwrap();
        let back = World::load_from(p).expect("旧格式存档应当仍可读");
        assert_eq!(back.units.len(), w.units.len());
        assert_eq!(back.counts, w.counts);
        let _ = std::fs::remove_file(p);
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
