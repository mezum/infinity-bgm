//! 曲名: ゲーム配信全般で違和感のない英単語の組み合わせ。語彙はテーマ (レース・RPG・宇宙・パズル・日常など) ごとに持ち、
//! テーマを重み付きで選んでから単語を選ぶ (レース系は全体の 1 割強)。ジャンル・長調 / 短調・テンポで重みを少し変える。
//! 実在の作品名やそれを強く連想させる語 (Apex・Sonic・Portal など) は入れない。

use super::Rng;
use crate::score::Genre;

/// テーマの語彙: (名前, 形容詞, 名詞, 動名詞)
pub(super) type Theme = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

/// テーマごとの語彙
pub(super) const THEMES: &[Theme] = &[
    (
        "race",
        &["Turbo", "Nitro", "Rapid", "Redline", "Supercharged"],
        &[
            "Highway",
            "Circuit",
            "Drift",
            "Overdrive",
            "Lap",
            "Boost",
            "Slipstream",
            "Speedway",
            "Corner",
            "Velocity",
        ],
        &["Racing", "Drifting"],
    ),
    (
        "fantasy",
        &[
            "Ancient",
            "Enchanted",
            "Mystic",
            "Arcane",
            "Golden",
            "Sacred",
            "Forgotten",
            "Royal",
        ],
        &[
            "Fortress", "Realm", "Crown", "Sword", "Spell", "Rune", "Tower", "Guild", "Ballad",
            "Oracle", "Citadel", "Grimoire",
        ],
        &["Casting", "Questing"],
    ),
    (
        "action",
        &[
            "Blazing", "Fearless", "Mighty", "Bold", "Swift", "Burning", "Iron", "Heroic",
        ],
        &[
            "Strike", "Dash", "Combo", "Showdown", "Clash", "Impact", "Duel", "Arena", "Finisher",
            "Charge", "Uppercut",
        ],
        &["Chasing", "Running", "Jumping"],
    ),
    (
        "space",
        &[
            "Cosmic", "Stellar", "Orbital", "Lunar", "Solar", "Astral", "Galactic",
        ],
        &[
            "Nebula",
            "Comet",
            "Orbit",
            "Starship",
            "Asteroid",
            "Pulsar",
            "Satellite",
            "Galaxy",
            "Meteor",
            "Quasar",
            "Stardust",
            "Eclipse",
        ],
        &["Floating", "Orbiting"],
    ),
    (
        "puzzle",
        &[
            "Clever",
            "Curious",
            "Mini",
            "Pixel",
            "8-Bit",
            "Colorful",
            "Bouncy",
            "Clockwork",
        ],
        &[
            "Puzzle",
            "Block",
            "Maze",
            "Cube",
            "Riddle",
            "Pattern",
            "Tile",
            "Marble",
            "Prism",
            "Domino",
            "Sprite",
            "Cartridge",
        ],
        &["Stacking", "Matching"],
    ),
    (
        "mystery",
        &[
            "Hidden", "Haunted", "Misty", "Secret", "Eerie", "Phantom", "Lost", "Pale",
        ],
        &[
            "Shadow",
            "Whisper",
            "Manor",
            "Fog",
            "Cipher",
            "Echo",
            "Labyrinth",
            "Clue",
            "Raven",
            "Attic",
            "Corridor",
            "Lantern",
        ],
        &["Searching", "Whispering"],
    ),
    (
        "cyber",
        &[
            "Neon",
            "Cyber",
            "Digital",
            "Chrome",
            "Electric",
            "Hyper",
            "Binary",
            "Virtual",
            "Synthetic",
        ],
        &[
            "Grid", "Network", "Signal", "Protocol", "Firewall", "Glitch", "Server", "Data",
            "Hologram", "Byte", "Code", "Terminal",
        ],
        &["Glitching", "Uploading"],
    ),
    (
        "adventure",
        &["Distant", "Endless", "Northern", "Faraway", "Brave", "Vast"],
        &[
            "Voyage",
            "Expedition",
            "Compass",
            "Trail",
            "Frontier",
            "Island",
            "Canyon",
            "Summit",
            "Map",
            "Ruins",
            "Harbor",
            "Oasis",
        ],
        &["Wandering", "Exploring", "Sailing"],
    ),
    (
        "sports",
        &["Final", "Perfect", "Fast", "Winning", "Clutch"],
        &[
            "Goal", "Match", "Kickoff", "Champion", "Stadium", "Score", "Trophy", "Overtime",
            "Sprint", "Slam", "Victory", "Relay",
        ],
        &["Sprinting", "Scoring"],
    ),
    (
        "cozy",
        &[
            "Cozy", "Sunny", "Gentle", "Sweet", "Lazy", "Happy", "Little", "Warm", "Fluffy",
            "Lucky",
        ],
        &[
            "Cafe",
            "Garden",
            "Picnic",
            "Bakery",
            "Afternoon",
            "Teatime",
            "Pancake",
            "Postcard",
            "Window",
            "Kitten",
            "Notebook",
            "Balloon",
        ],
        &["Dancing", "Dreaming", "Baking"],
    ),
    (
        "nature",
        &[
            "Stormy", "Rainy", "Frozen", "Crystal", "Verdant", "Autumn", "Blue", "Breezy",
        ],
        &[
            "Storm", "Rain", "Thunder", "Aurora", "River", "Forest", "Ocean", "Blossom", "Breeze",
            "Glacier", "Rainbow", "Wave",
        ],
        &["Falling", "Shining", "Blooming"],
    ),
    (
        "time",
        &[
            "Midnight", "Twilight", "Morning", "Evening", "Weekend", "Summer", "Winter",
        ],
        &[
            "Dawn",
            "Dusk",
            "Sunrise",
            "Sunset",
            "Moonlight",
            "Nightfall",
            "Daybreak",
            "Starlight",
            "Skyline",
            "Horizon",
            "Afterglow",
            "Mirage",
        ],
        &["Rising", "Waiting"],
    ),
];

/// 実在の作品名・強く連想させる組み合わせ (小文字の部分一致)。語彙からは外してあるが、組み合わせで偶然できるものを弾く
pub(crate) const BLOCKED: &[&str] = &[
    "final fantasy",
    "dark souls",
    "mega man",
    "street fighter",
    "metal gear",
    "kingdom hearts",
    "dragon quest",
    "monster hunter",
    "star fox",
    "sonic",
    "mario",
    "zelda",
    "pokemon",
    "tetris",
    "pac-man",
    "apex",
    "outrun",
    "burnout",
    "need for speed",
    "gran turismo",
    "ridge racer",
    "halo",
    "portal",
    "destiny",
    "minecraft",
    "fortnite",
    "overwatch",
    "starfield",
    "uncharted",
    "haunted mansion",
    "full throttle",
    "silent hill",
    "resident evil",
    "lunar legend",
    "hollow knight",
    "elden ring",
    "chrono trigger",
    "secret of mana",
    "shadow of the colossus",
    "rocket league",
    "counter strike",
    "crystal castle",
    "tiny tower",
    "horizon dawn",
    "horizon zero",
    "lucky star",
    "golden sun",
    "neon white",
    "hyper light",
    "clash of clans",
    "rainbow six",
    "rainbow road",
    "midnight club",
    "iron man",
];

/// テーマの重み。レース系は控えめ (1 単語あたり約 6%、2 語の曲名で 1 割強に入る)。
/// 短調は夜・謎寄り、長調は日常・自然寄り、チップチューンはピクセル寄り、など少しだけ傾ける
fn weights(genre: Genre, minor: bool, bpm: f64) -> Vec<f64> {
    THEMES
        .iter()
        .map(|t| {
            let mut w = if t.0 == "race" { 0.7 } else { 1.0 };
            let boost = match (t.0, genre) {
                ("puzzle", Genre::Chiptune) => 1.8,
                ("cyber", Genre::Chiptune | Genre::Edm) => 1.3,
                ("space", Genre::Trance) => 1.5,
                ("action", Genre::Edm) => 1.4,
                ("race", Genre::Eurobeat) => 1.4,
                ("cozy" | "time", Genre::House) => 1.3,
                _ => 1.0,
            };
            w *= boost;
            w *= match (t.0, minor) {
                ("mystery", true) => 1.6,
                ("time", true) => 1.3,
                ("cozy", true) => 0.6,
                ("cozy", false) => 1.3,
                ("nature", false) => 1.2,
                _ => 1.0,
            };
            if bpm >= 147.0 && matches!(t.0, "action" | "sports") {
                w *= 1.2;
            }
            w
        })
        .collect()
}

/// 曲名の単語 (比較用に小文字。of / the は除く)
pub(crate) fn words(title: &str) -> Vec<String> {
    title
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| w != "of" && w != "the")
        .collect()
}

/// 曲名を作る。`avoid` の単語 (小文字) を含む候補は引き直す (連続再生で直近の曲と被らないように)
pub(super) fn make(seed: u64, genre: Genre, minor: bool, bpm: f64, avoid: &[String]) -> String {
    let mut rng = Rng::new(seed, "title");
    let w = weights(genre, minor, bpm);
    let tw: Vec<(usize, f64)> = w.iter().copied().enumerate().collect();
    let mut best = String::new();
    for _ in 0..30 {
        let mut theme = || THEMES[*rng.weighted(&tw)];
        let (t1, t2) = (theme(), theme());
        // 型: 形容詞 + 名詞、名詞 + 名詞、名詞 of (the) 名詞、1 語、The + 名詞、動名詞 (+ the) + 名詞
        let pattern = *rng.weighted(&[
            (0, 0.42),
            (1, 0.16),
            (2, 0.12),
            (3, 0.05),
            (4, 0.06),
            (5, 0.19),
        ]);
        let adj = *rng.pick(t1.1);
        let (n1, n2) = (*rng.pick(t1.2), *rng.pick(t2.2));
        let ger = *rng.pick(t1.3);
        let the = rng.chance(0.5);
        let t = match pattern {
            0 => format!("{adj} {n2}"),
            1 => format!("{n1} {n2}"),
            2 if the => format!("{n1} of the {n2}"),
            2 => format!("{n1} of {n2}"),
            3 => n2.to_string(),
            4 => format!("The {n2}"),
            _ if the => format!("{ger} the {n2}"),
            _ => format!("{ger} {n2}"),
        };
        let ws = words(&t);
        let dup = ws.iter().enumerate().any(|(i, x)| ws[..i].contains(x));
        let lower = t.to_ascii_lowercase();
        let dup = dup || BLOCKED.iter().any(|b| lower.contains(b));
        if !dup && !ws.iter().any(|x| avoid.contains(x)) {
            return t;
        }
        if best.is_empty() && !dup {
            best = t;
        }
    }
    best
}
