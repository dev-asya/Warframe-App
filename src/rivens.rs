//! Riven maths: base values, disposition, the roll window and letter grades.
//!
//! value = base x disposition x multiplier, and a roll lands anywhere in 90%..110% of that.
//! The multipliers per (positives, negatives) and the grade bands follow wiki.warframe.com's Riven
//! Mods page.
//!
//! A grade only says how the roll compares with an average roll - never whether the stats are
//! any good on the weapon.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::config::{self, Platform};
use crate::difflib::py_round;
use crate::gamedata::{Catalog, Item};
use crate::net;
use crate::now;
use crate::sources::{Inventory, RivenRoll};

/// How a stat's number is shown on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Percent,
    Metres,
    Seconds,
    Count,
    /// Faction damage. The base values here are percentages (45 means x1.45); the card may show
    /// either form, and the OCR reader converts multipliers to percentages.
    Multiplier,
}

impl Unit {
    /// Half a step of the last digit the card prints: one decimal for percentages, metres and
    /// seconds, whole counts, and two decimals of a multiplier ("x1.45", half a percentage point).
    /// A printed value can be this far from the roll it shows.
    pub fn rounding(self) -> f64 {
        match self {
            Unit::Percent | Unit::Metres | Unit::Seconds => 0.05,
            Unit::Count | Unit::Multiplier => 0.5,
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Unit::Percent | Unit::Multiplier => "%",
            Unit::Metres => "m",
            Unit::Seconds => "s",
            Unit::Count => "",
        }
    }
}

/// Which way a stat can roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Either,
    PositiveOnly,
    NegativeOnly,
}

pub struct Stat {
    pub name: &'static str,
    pub unit: Unit,
    /// Base value per weapon class: rifle, shotgun, pistol, archgun, melee.
    pub base: [Option<f64>; 5],
    pub sign: Sign,
    /// Only reachable through the Riven Splicer.
    pub spliced: bool,
    /// Printed with the opposite sign: Recoil's good rolls are reductions ("-91.1% Weapon
    /// Recoil"), its curse an increase (the wiki's Riven Mods tables).
    pub inverted: bool,
}

impl Stat {
    /// Whether a riven of this weapon class can have the stat as a negative (or a positive), as
    /// the game export has it: guns can lose damage, melee weapons cannot.
    fn can_be(&self, class: usize, negative: bool) -> bool {
        match self.sign {
            Sign::Either => !(negative && class == MELEE && self.name == "Damage"),
            Sign::PositiveOnly => !negative,
            Sign::NegativeOnly => negative,
        }
    }
}

const MELEE: usize = 4;

/// Every riven attribute and its base value, from wiki.warframe.com's Riven Mods page ("Base
/// Values" and "Spliced Values", both taken from DE's Public Export ExportUpgrades_en.json).
#[rustfmt::skip]
pub static STATS: &[Stat] = &[
    // The 32 regular attributes.
    Stat { name: "Damage", unit: Unit::Percent, base: [Some(165.0), Some(164.7), Some(219.6), Some(99.9), Some(164.7)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Multishot", unit: Unit::Percent, base: [Some(90.0), Some(119.7), Some(119.7), Some(60.3), None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Critical Chance", unit: Unit::Percent, base: [Some(149.99), Some(90.0), Some(149.99), Some(99.9), Some(180.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Critical Damage", unit: Unit::Percent, base: [Some(119.997), Some(90.0), Some(90.0), Some(80.1), Some(90.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Fire Rate / Attack Speed", unit: Unit::Percent, base: [Some(60.03), Some(90.0), Some(74.7), Some(60.03), Some(54.9)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Status Chance", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(60.3), Some(90.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Status Duration", unit: Unit::Percent, base: [Some(99.99), Some(99.99), Some(99.99), Some(99.99), Some(99.99)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Magazine Capacity", unit: Unit::Percent, base: [Some(49.995), Some(49.995), Some(49.995), Some(60.3), None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Ammo Maximum", unit: Unit::Percent, base: [Some(49.95), Some(90.0), Some(90.0), Some(99.9), None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Reload Speed", unit: Unit::Percent, base: [Some(49.995), Some(49.995), Some(49.995), Some(99.9), None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Punch Through", unit: Unit::Metres, base: [Some(2.7), Some(2.7), Some(2.7), Some(2.7), None], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Projectile Speed", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), None, None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Recoil", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), None], sign: Sign::Either, spliced: false, inverted: true },
    Stat { name: "Zoom", unit: Unit::Percent, base: [Some(59.99), Some(41.994), Some(80.1), Some(59.99), None], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Heat Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(119.7), Some(90.0)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Cold Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(119.7), Some(90.0)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Electricity Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(119.7), Some(90.0)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Toxin Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(119.7), Some(90.0)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Impact Damage", unit: Unit::Percent, base: [Some(119.97), Some(119.97), Some(119.97), Some(90.0), Some(119.7)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Puncture Damage", unit: Unit::Percent, base: [Some(119.997), Some(119.997), Some(119.997), Some(90.0), Some(119.997)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Slash Damage", unit: Unit::Percent, base: [Some(119.97), Some(119.97), Some(119.97), Some(90.0), Some(119.7)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Damage to Grineer", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Damage to Corpus", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Damage to Infested", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Range", unit: Unit::Metres, base: [None, None, None, None, Some(1.94)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Combo Duration", unit: Unit::Seconds, base: [None, None, None, None, Some(8.1)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Finisher Damage", unit: Unit::Percent, base: [None, None, None, None, Some(119.7)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Heavy Attack Efficiency", unit: Unit::Percent, base: [None, None, None, None, Some(73.44)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Initial Combo", unit: Unit::Count, base: [None, None, None, None, Some(24.5)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Slide Critical Chance", unit: Unit::Percent, base: [None, None, None, None, Some(120.0)], sign: Sign::Either, spliced: false, inverted: false },
    Stat { name: "Additional Combo Count Chance", unit: Unit::Percent, base: [None, None, None, None, Some(58.77)], sign: Sign::PositiveOnly, spliced: false, inverted: false },
    Stat { name: "Chance to Gain Combo Count", unit: Unit::Percent, base: [None, None, None, None, Some(104.85)], sign: Sign::NegativeOnly, spliced: false, inverted: false },
    // The 18 spliced attributes (Riven Splicer).
    Stat { name: "Ammo Efficiency", unit: Unit::Percent, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), None], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Blast Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Corrosive Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Damage to Orokin", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Damage to Scaldra", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Damage to Techrot", unit: Unit::Multiplier, base: [Some(45.0), Some(45.0), Some(45.0), Some(45.0), Some(45.0)], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Gas Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Heavy Attack Wind Up Speed", unit: Unit::Percent, base: [None, None, None, None, Some(119.7)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Magnetic Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Melee Damage On Heavy Attack", unit: Unit::Percent, base: [None, None, None, None, Some(119.7)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Parry Angle", unit: Unit::Percent, base: [None, None, None, None, Some(81.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Radiation Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Reload While Holstered", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), None, None], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Slam Attack Damage", unit: Unit::Percent, base: [None, None, None, None, Some(119.7)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Status Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Viral Damage", unit: Unit::Percent, base: [Some(90.0), Some(90.0), Some(90.0), Some(90.0), Some(90.0)], sign: Sign::PositiveOnly, spliced: true, inverted: false },
    Stat { name: "Weakpoint Damage", unit: Unit::Percent, base: [Some(225.0), Some(225.0), Some(225.0), Some(225.0), None], sign: Sign::Either, spliced: true, inverted: false },
    Stat { name: "Weakpoint Critical Chance", unit: Unit::Percent, base: [Some(247.5), Some(247.5), Some(247.5), Some(247.5), None], sign: Sign::Either, spliced: true, inverted: false },
];

/// How the card words each stat, lower-case and letters only, as the OCR reader sees it. Several
/// wordings per stat: older cards, wrapped lines and the wiki's own names all occur.
#[rustfmt::skip]
pub static WORDING: &[(&str, &str)] = &[
    ("damage", "Damage"), ("melee damage", "Damage"), ("multishot", "Multishot"),
    ("critical chance", "Critical Chance"), ("critical damage", "Critical Damage"),
    ("critical chance for slide attack", "Slide Critical Chance"),
    ("critical chance on slide attack", "Slide Critical Chance"),
    ("slide critical chance", "Slide Critical Chance"),
    ("fire rate", "Fire Rate / Attack Speed"), ("attack speed", "Fire Rate / Attack Speed"),
    ("status chance", "Status Chance"), ("status duration", "Status Duration"),
    ("magazine capacity", "Magazine Capacity"), ("ammo maximum", "Ammo Maximum"),
    ("reload speed", "Reload Speed"), ("punch through", "Punch Through"),
    ("projectile speed", "Projectile Speed"), ("projectile flight speed", "Projectile Speed"),
    ("flight speed", "Projectile Speed"),
    ("recoil", "Recoil"), ("weapon recoil", "Recoil"), ("zoom", "Zoom"),
    ("heat", "Heat Damage"), ("cold", "Cold Damage"), ("electricity", "Electricity Damage"),
    ("toxin", "Toxin Damage"), ("impact", "Impact Damage"), ("puncture", "Puncture Damage"),
    ("slash", "Slash Damage"),
    ("damage to grineer", "Damage to Grineer"), ("damage to corpus", "Damage to Corpus"),
    ("damage to infested", "Damage to Infested"), ("damage vs grineer", "Damage to Grineer"),
    ("damage vs corpus", "Damage to Corpus"), ("damage vs infested", "Damage to Infested"),
    ("range", "Range"), ("melee range", "Range"), ("combo duration", "Combo Duration"),
    ("finisher damage", "Finisher Damage"), ("initial combo", "Initial Combo"),
    ("heavy attack efficiency", "Heavy Attack Efficiency"),
    ("channeling efficiency", "Heavy Attack Efficiency"),
    ("additional combo count chance", "Additional Combo Count Chance"),
    ("chance to gain combo count", "Chance to Gain Combo Count"),
    ("chance to gain extra combo count", "Chance to Gain Combo Count"),
    // Spliced attributes.
    ("ammo efficiency", "Ammo Efficiency"), ("blast", "Blast Damage"), ("corrosive", "Corrosive Damage"),
    ("gas", "Gas Damage"), ("magnetic", "Magnetic Damage"), ("radiation", "Radiation Damage"),
    ("viral", "Viral Damage"),
    ("damage to orokin", "Damage to Orokin"), ("damage to scaldra", "Damage to Scaldra"),
    ("damage to techrot", "Damage to Techrot"), ("damage vs orokin", "Damage to Orokin"),
    ("damage vs scaldra", "Damage to Scaldra"), ("damage vs techrot", "Damage to Techrot"),
    ("heavy attack wind up speed", "Heavy Attack Wind Up Speed"),
    ("melee damage on heavy attack", "Melee Damage On Heavy Attack"),
    ("parry angle", "Parry Angle"), ("reload while holstered", "Reload While Holstered"),
    ("slam attack damage", "Slam Attack Damage"), ("status damage", "Status Damage"),
    ("weakpoint damage", "Weakpoint Damage"), ("weak point damage", "Weakpoint Damage"),
    ("weakpoint critical chance", "Weakpoint Critical Chance"),
    ("weak point critical chance", "Weakpoint Critical Chance"),
];

/// What every riven's uid contains.
pub const UID_PART: &str = "/Upgrades/Mods/Randomized/";

/// The game's tag of each stat, its name here, and the start and end it gives a riven's name.
/// From the game export (warframe-public-export-plus) and warframe.market's riven attributes,
/// 2026-12-30.
#[rustfmt::skip]
static TAGS: &[(&str, &str, &str, &str)] = &[
    ("ComboDurationMod", "Combo Duration", "tempi", "nem"),
    ("SlideAttackCritChanceMod", "Slide Critical Chance", "pleci", "nent"),
    ("WeaponAmmoEfficiency", "Ammo Efficiency", "parci", "pia"),
    ("WeaponAmmoMaxMod", "Ammo Maximum", "ampi", "bin"),
    ("WeaponArmorPiercingDamageMod", "Puncture Damage", "insi", "cak"),
    ("WeaponBlastDamageMod", "Blast Damage", "fraga", "tus"),
    ("WeaponClipMaxMod", "Magazine Capacity", "arma", "tin"),
    ("WeaponCorrosiveDamageMod", "Corrosive Damage", "cori", "or"),
    ("WeaponCritChanceMod", "Critical Chance", "crita", "cron"),
    ("WeaponCritDamageMod", "Critical Damage", "acri", "tis"),
    ("WeaponDamageAmountMod", "Damage", "visi", "ata"),
    ("WeaponElectricityDamageMod", "Electricity Damage", "vexi", "tio"),
    ("WeaponFactionDamageCorpus", "Damage to Corpus", "manti", "tron"),
    ("WeaponFactionDamageGrineer", "Damage to Grineer", "argi", "con"),
    ("WeaponFactionDamageInfested", "Damage to Infested", "pura", "ada"),
    ("WeaponFactionDamageOrokin", "Damage to Orokin", "effi", "tas"),
    ("WeaponFactionDamageScaldra", "Damage to Scaldra", "exsi", "llo"),
    ("WeaponFactionDamageTechrot", "Damage to Techrot", "muti", "gia"),
    ("WeaponFireDamageMod", "Heat Damage", "igni", "pha"),
    ("WeaponFireIterationsMod", "Multishot", "sati", "can"),
    ("WeaponFireRateMod", "Fire Rate / Attack Speed", "croni", "dra"),
    ("WeaponFreezeDamageMod", "Cold Damage", "geli", "do"),
    ("WeaponGasDamageMod", "Gas Damage", "cali", "fel"),
    ("WeaponImpactDamageMod", "Impact Damage", "magna", "ton"),
    ("WeaponMagazineReloadHolstered", "Reload While Holstered", "parci", "pia"),
    ("WeaponMagneticDamageMod", "Magnetic Damage", "magni", "bra"),
    ("WeaponMeleeComboBonusOnHitMod", "Additional Combo Count Chance", "laci", "nus"),
    ("WeaponMeleeComboEfficiencyMod", "Heavy Attack Efficiency", "forti", "us"),
    ("WeaponMeleeComboInitialBonusMod", "Initial Combo", "para", "um"),
    ("WeaponMeleeComboPointsOnHitMod", "Chance to Gain Combo Count", "", ""),
    ("WeaponMeleeDamageMod", "Damage", "visi", "ata"),
    ("WeaponMeleeFactionDamageCorpus", "Damage to Corpus", "manti", "tron"),
    ("WeaponMeleeFactionDamageGrineer", "Damage to Grineer", "argi", "con"),
    ("WeaponMeleeFactionDamageInfested", "Damage to Infested", "pura", "ada"),
    ("WeaponMeleeFinisherDamageMod", "Finisher Damage", "exi", "cta"),
    ("WeaponMeleeHeavyAttackChargeMod", "Heavy Attack Wind Up Speed", "laci", "nus"),
    ("WeaponMeleeHeavyAttackDamageMod", "Melee Damage On Heavy Attack", "laci", "nus"),
    ("WeaponMeleeParryAngleMod", "Parry Angle", "laci", "nus"),
    ("WeaponMeleeRangeIncMod", "Range", "locti", "tor"),
    ("WeaponMeleeSlamDamageMod", "Slam Attack Damage", "laci", "nus"),
    ("WeaponProcTimeMod", "Status Duration", "deci", "des"),
    ("WeaponProjectileSpeedMod", "Projectile Speed", "conci", "nak"),
    ("WeaponPunctureDepthMod", "Punch Through", "lexi", "nok"),
    ("WeaponRadiationDamageMod", "Radiation Damage", "radi", "lo"),
    ("WeaponRecoilReductionMod", "Recoil", "zeti", "mag"),
    ("WeaponReloadSpeedMod", "Reload Speed", "feva", "tak"),
    ("WeaponSlashDamageMod", "Slash Damage", "sci", "sus"),
    ("WeaponStatusDamage", "Status Damage", "plaga", "mna"),
    ("WeaponStunChanceMod", "Status Chance", "hexa", "dex"),
    ("WeaponToxinDamageMod", "Toxin Damage", "toxi", "tox"),
    ("WeaponViralDamageMod", "Viral Damage", "cari", "sco"),
    ("WeaponWeakpointCriticalChance", "Weakpoint Critical Chance", "exiti", "eus"),
    ("WeaponWeakpointDamage", "Weakpoint Damage", "eni", "vo"),
    ("WeaponZoomFovMod", "Zoom", "hera", "lis"),
];

fn tag(tag: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    TAGS.iter().find(|t| t.0 == tag)
}

pub fn stat(name: &str) -> Option<&'static Stat> {
    STATS.iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

pub const VARIANCE: f64 = 0.10;

/// warframe.market's slug for a stat (its `/v2/riven/attributes`, checked 2026-11-09: the same 50
/// attributes as `STATS`).
pub fn market_slug(stat: &str) -> Option<&'static str> {
    Some(match stat {
        "Damage" => "base_damage_/_melee_damage",
        "Multishot" => "multishot",
        "Critical Chance" => "critical_chance",
        "Critical Damage" => "critical_damage",
        "Fire Rate / Attack Speed" => "fire_rate_/_attack_speed",
        "Status Chance" => "status_chance",
        "Status Duration" => "status_duration",
        "Magazine Capacity" => "magazine_capacity",
        "Ammo Maximum" => "ammo_maximum",
        "Reload Speed" => "reload_speed",
        "Punch Through" => "punch_through",
        "Projectile Speed" => "projectile_speed",
        "Recoil" => "recoil",
        "Zoom" => "zoom",
        "Heat Damage" => "heat_damage",
        "Cold Damage" => "cold_damage",
        "Electricity Damage" => "electric_damage",
        "Toxin Damage" => "toxin_damage",
        "Impact Damage" => "impact_damage",
        "Puncture Damage" => "puncture_damage",
        "Slash Damage" => "slash_damage",
        "Damage to Grineer" => "damage_vs_grineer",
        "Damage to Corpus" => "damage_vs_corpus",
        "Damage to Infested" => "damage_vs_infested",
        "Range" => "range",
        "Combo Duration" => "combo_duration",
        "Finisher Damage" => "finisher_damage",
        "Heavy Attack Efficiency" => "channeling_efficiency",
        "Initial Combo" => "channeling_damage",
        "Slide Critical Chance" => "critical_chance_on_slide_attack",
        "Additional Combo Count Chance" => "chance_to_gain_extra_combo_count",
        "Chance to Gain Combo Count" => "chance_to_gain_combo_count",
        "Ammo Efficiency" => "ammo_efficiency",
        "Blast Damage" => "blast",
        "Corrosive Damage" => "corrosive",
        "Damage to Orokin" => "damage_to_orokin",
        "Damage to Scaldra" => "damage_to_scaldra",
        "Damage to Techrot" => "damage_to_techrot",
        "Gas Damage" => "gas",
        "Heavy Attack Wind Up Speed" => "heavy_attack_wind_up_speed",
        "Magnetic Damage" => "magnetic",
        "Melee Damage On Heavy Attack" => "melee_damage_on_heavy_attack",
        "Parry Angle" => "parry_angle",
        "Radiation Damage" => "radiation",
        "Reload While Holstered" => "magazine_reloaded_s_when_holstered",
        "Slam Attack Damage" => "slam_attack_damage",
        "Status Damage" => "status_damage",
        "Viral Damage" => "viral",
        "Weakpoint Damage" => "weak_point_damage",
        "Weakpoint Critical Chance" => "weak_point_critical_chance",
        _ => return None,
    })
}

/// (bonus, malus) per (positives, negatives).
pub fn multipliers(positives: u8, negatives: u8) -> Option<(f64, f64)> {
    match (positives, negatives) {
        (2, 0) => Some((0.99, 0.0)),
        (2, 1) => Some((1.2375, -0.495)),
        (3, 0) => Some((0.75, 0.0)),
        (3, 1) => Some((0.9375, -0.75)),
        _ => None,
    }
}

/// 2.5-point bands across the +-10% roll window.
pub fn grade_for(deviation_pct: f64) -> &'static str {
    const BANDS: [(f64, &str); 7] =
        [(7.5, "A+"), (5.0, "A"), (2.5, "A-"), (0.0, "B+"), (-2.5, "B"), (-5.0, "B-"), (-7.5, "C")];
    BANDS.iter().find(|(lo, _)| deviation_pct >= *lo).map_or("C-", |(_, g)| g)
}

fn class_index(item: &Item) -> usize {
    match item.riven_class.as_str() {
        "shotgun" => 1,
        "pistol" => 2,
        "archgun" => 3,
        "melee" => MELEE,
        _ => 0,
    }
}

#[derive(Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StatRow {
    pub stat: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub centre: f64,
    pub max: f64,
    pub spliced: bool,
    /// It can roll as a positive, and as a negative.
    pub positive: bool,
    pub negative: bool,
    #[serde(rename = "negMin", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub neg_min: Option<f64>,
    #[serde(rename = "negCentre", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub neg_centre: Option<f64>,
    #[serde(rename = "negMax", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub neg_max: Option<f64>,
}

/// Every stat this weapon can roll, with its min / centre / max value.
pub fn stat_table(item: &Item, positives: u8, negatives: u8) -> Vec<StatRow> {
    let (Some(dispo), Some((bonus, malus))) = (item.disposition, multipliers(positives, negatives)) else {
        return Vec::new();
    };
    let ix = class_index(item);
    STATS
        .iter()
        .filter_map(|s| {
            let base = s.base[ix]?;
            let centre = base * dispo * bonus;
            let neg = (malus != 0.0).then(|| base * dispo * malus.abs());
            Some(StatRow {
                stat: s.name,
                unit: s.unit.suffix(),
                min: py_round(centre * (1.0 - VARIANCE), 2),
                centre: py_round(centre, 2),
                max: py_round(centre * (1.0 + VARIANCE), 2),
                spliced: s.spliced,
                positive: s.can_be(ix, false),
                negative: s.can_be(ix, true),
                neg_min: neg.map(|c| py_round(c * (1.0 - VARIANCE), 2)),
                neg_centre: neg.map(|c| py_round(c, 2)),
                neg_max: neg.map(|c| py_round(c * (1.0 + VARIANCE), 2)),
            })
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Graded {
    pub stat: &'static str,
    pub value: f64,
    pub centre: f64,
    pub deviation: f64,
    pub grade: &'static str,
    pub negative: bool,
    /// The card prints this stat with the opposite sign (Recoil): show `-` for a good roll.
    pub inverted: bool,
    /// The value as the card prints it, sign and unit included ("+57.5%", "−91.1%", "+1.2m"):
    /// what every view shows.
    pub printed: String,
    /// A real roll always lands within +-10% of the centre. Outside that, the stat count or the
    /// weapon is wrong - worth saying so rather than printing a confident C-.
    #[serde(rename = "outOfRange")]
    pub out_of_range: bool,
    /// The stat cannot roll with this sign at all, so the sign was misread.
    #[serde(rename = "signConflict")]
    pub sign_conflict: bool,
}

/// Grades one rolled stat the way a riven grader does: its deviation from the centre roll.
pub fn grade_roll(
    item: &Item,
    stat_name: &str,
    value: f64,
    positives: u8,
    negatives: u8,
    is_negative: bool,
) -> Option<Graded> {
    grade_scaled(item, stat_name, value, positives, negatives, is_negative, 1.0)
}

/// How much a riven's stats grow from `rank` to rank 8, the highest.
pub fn rank_scale(rank: u8) -> f64 {
    9.0 / (f64::from(rank.min(8)) + 1.0)
}

/// `grade_roll` for a value printed below the highest rank: `scale` (`rank_scale`) brings it, and
/// the rounding it was printed with, up to rank 8.
pub fn grade_scaled(
    item: &Item,
    stat_name: &str,
    value: f64,
    positives: u8,
    negatives: u8,
    is_negative: bool,
    scale: f64,
) -> Option<Graded> {
    let value = value * scale;
    let s = stat(stat_name)?;
    let base = s.base[class_index(item)]?;
    let dispo = item.disposition?;
    let (bonus, malus) = multipliers(positives, negatives)?;
    let centre = base * dispo * if is_negative { malus.abs() } else { bonus };
    if centre == 0.0 {
        return None;
    }
    let mag = value.abs();
    // A negative is better when it is smaller, so the sign of the deviation flips.
    let dev = if is_negative { (centre - mag) / centre } else { (mag - centre) / centre } * 100.0;
    let sign_conflict = !s.can_be(class_index(item), is_negative);
    // The card prints a rounded value: on a small stat (a metre of range) that rounding alone
    // moves it several percent, so the window is widened by it.
    let out_of_range = (mag - centre).abs() > centre * VARIANCE + s.unit.rounding() * scale + 1e-9;
    let minus = is_negative != s.inverted;
    // The card's own precision; it only matters for a value that was worked out (a lower rank, a
    // roll from the inventory).
    let shown = py_round(mag, 1);
    let printed = format!("{}{shown}{}", if minus { "\u{2212}" } else { "+" }, s.unit.suffix());
    Some(Graded {
        stat: s.name,
        value,
        centre: py_round(centre, 2),
        deviation: py_round(dev, 3),
        grade: grade_for(dev),
        negative: is_negative,
        inverted: s.inverted,
        printed,
        out_of_range,
        sign_conflict,
    })
}

/// The grade of the average roll over all stats; none without stats.
pub fn overall(stats: &[Graded]) -> Option<&'static str> {
    (!stats.is_empty()).then(|| grade_for(stats.iter().map(|g| g.deviation).sum::<f64>() / stats.len() as f64))
}

/// An unveiled riven in the inventory, graded. Its values are those of rank 8.
#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OwnedRiven {
    pub weapon: String,
    /// The riven's own name ("Visi-critacron").
    pub name: String,
    pub image: Option<String>,
    pub class: String,
    pub disposition: Option<f64>,
    pub dots: Option<i64>,
    pub rank: i64,
    pub rerolls: i64,
    pub mastery: i64,
    pub polarity: Option<&'static str>,
    pub positives: u8,
    pub negatives: u8,
    pub stats: Vec<Graded>,
    /// The grade of the average roll, and that average's deviation.
    pub overall: Option<&'static str>,
    pub deviation: f64,
}

#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OwnedRivens {
    /// The inventory says which rivens are held. False without one, and for one read before
    /// rivens were kept.
    pub known: bool,
    /// Rivens still veiled.
    pub veiled: i64,
    /// Unveiled rivens whose weapon or stats this app's data does not have.
    pub unreadable: usize,
    pub rows: Vec<OwnedRiven>,
}

/// The name the game gives a riven: its stats' syllables, the best roll first
/// ("Visi-critacron", "Satitis").
fn riven_name(positives: &[(String, f64)]) -> String {
    let mut sorted: Vec<_> = positives.iter().filter_map(|(t, roll)| Some((tag(t)?, *roll))).collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut name = String::new();
    for (i, (t, _)) in sorted.iter().enumerate() {
        if i > 0 && i + 1 < sorted.len() {
            name.push('-');
        }
        name.push_str(if i + 1 == sorted.len() { t.3 } else { t.2 });
    }
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn polarity_name(ap: &str) -> Option<&'static str> {
    Some(match ap {
        "AP_ATTACK" => "Madurai",
        "AP_DEFENSE" => "Vazarin",
        "AP_TACTIC" => "Naramon",
        _ => return None,
    })
}

fn owned_riven(catalog: &Catalog, r: &RivenRoll) -> Option<OwnedRiven> {
    // Two rivens name the type their weapons are built from, not the weapon.
    let weapon = match r.weapon.as_str() {
        "/Lotus/Weapons/Tenno/Shotgun/QuadShotgunBase" => "/Lotus/Weapons/Tenno/Shotgun/QuadShotgun",
        "/Lotus/Weapons/Tenno/Melee/Dagger/DarkDaggerBase" => "/Lotus/Weapons/Tenno/Melee/Dagger/DarkDagger",
        uid => uid,
    };
    let it = catalog.items.get(weapon)?;
    let (pos, neg) = (r.positives.len() as u8, r.negatives.len() as u8);
    let (bonus, malus) = multipliers(pos, neg)?;
    let rolls = r.positives.iter().map(|p| (p, false)).chain(r.negatives.iter().map(|n| (n, true)));
    let stats = rolls
        .map(|((t, roll), negative)| {
            let s = stat(tag(t)?.1)?;
            let centre = s.base[class_index(it)]? * it.disposition? * if negative { malus.abs() } else { bonus };
            grade_roll(it, s.name, centre * (1.0 - VARIANCE + 2.0 * VARIANCE * roll), pos, neg, negative)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(OwnedRiven {
        weapon: it.name.clone(),
        name: riven_name(&r.positives),
        image: crate::gamedata::image_url(it.image.as_deref()),
        class: it.riven_class.clone(),
        disposition: it.disposition.map(|d| py_round(d, 3)),
        dots: it.dispo_dots,
        rank: r.rank,
        rerolls: r.rerolls,
        mastery: r.mastery,
        polarity: r.polarity.as_deref().and_then(polarity_name),
        positives: pos,
        negatives: neg,
        overall: overall(&stats),
        deviation: py_round(stats.iter().map(|g| g.deviation).sum::<f64>() / stats.len() as f64, 3),
        stats,
    })
}

/// The rivens in the inventory, the best rolled first.
pub fn owned(catalog: &Catalog, inv: Option<&Inventory>) -> OwnedRivens {
    let Some((inv, rolls)) = inv.and_then(|i| Some((i, i.rivens.as_ref()?))) else {
        return OwnedRivens { known: false, veiled: 0, unreadable: 0, rows: Vec::new() };
    };
    let mut rows: Vec<OwnedRiven> = rolls.iter().filter_map(|r| owned_riven(catalog, r)).collect();
    rows.sort_by(|a, b| b.deviation.total_cmp(&a.deviation).then_with(|| a.weapon.cmp(&b.weapon)));
    // Veiled ones are a stack, or an upgrade without rolls once its challenge is known.
    let stacks: i64 = inv.counts.iter().filter(|(uid, _)| uid.contains(UID_PART)).map(|(_, n)| n).sum();
    let single: usize =
        inv.upgrades.iter().flatten().filter(|(uid, _)| uid.contains(UID_PART)).map(|(_, copies)| copies.len()).sum();
    OwnedRivens {
        known: true,
        veiled: stacks + single.saturating_sub(rolls.len()) as i64,
        unreadable: rolls.len() - rows.len(),
        rows,
    }
}

/// The names a weapon's rivens may be traded under: its own, then that of the weapon it is a
/// variant of (a Boltor Prime takes Boltor rivens).
pub fn traded_names(weapon: &str) -> Vec<&str> {
    const BEFORE: [&str; 13] = [
        "Prisma ", "Mara ", "Kuva ", "Tenet ", "Coda ", "Telos ", "Synoid ", "Secura ", "Rakta ", "Sancti ", "Vaykor ",
        "Dex ", "Mk1-",
    ];
    const AFTER: [&str; 3] = [" Prime", " Vandal", " Wraith"];
    let mut names = vec![weapon];
    names.extend(BEFORE.iter().find_map(|p| weapon.strip_prefix(p)));
    names.extend(AFTER.iter().find_map(|s| weapon.strip_suffix(s)));
    names
}

/// The (positives, negatives) a riven was rolled with, from the stats read off its card, and how
/// many of its stats were not read at all.
///
/// The multiplier depends on that count, and OCR can lose a whole stat line on a busy background:
/// then the read count picks the wrong multiplier and every grade comes out ~20% off. The values
/// settle it - normally exactly one count puts every reading inside the +-10% roll window. A line
/// can go missing but cannot appear, so only counts at least as large as the read one are tried.
pub fn infer_counts(item: &Item, stats: &[(&str, f64, bool)]) -> (u8, u8, u8) {
    let neg = stats.iter().filter(|s| s.2).count();
    let pos = stats.len() - neg;
    let read = (pos.clamp(2, 3) as u8, neg.min(1) as u8);
    let fits = |(p, n): (u8, u8)| {
        stats.iter().all(|&(stat, value, negative)| {
            grade_roll(item, stat, value, p, n, negative).is_some_and(|g| !g.out_of_range)
        })
    };
    let unread = |p: u8, n: u8| (p + n).saturating_sub(stats.len() as u8);
    if fits(read) {
        return (read.0, read.1, unread(read.0, read.1));
    }
    let options: Vec<(u8, u8)> = [(2, 0), (2, 1), (3, 0), (3, 1)]
        .into_iter()
        .filter(|&(p, n)| p as usize >= pos && n as usize >= neg && fits((p, n)))
        .collect();
    match options[..] {
        [(p, n)] => (p, n, unread(p, n)),
        _ => (read.0, read.1, unread(read.0, read.1)),
    }
}

/// Kuva for the next cycle of a riven cycled `done` times; a locked trait doubles it (guides of
/// 2026 agree on both; the price stops rising at the tenth cycle).
pub fn cycle_cost(done: i64) -> i64 {
    const COSTS: [i64; 10] = [900, 1000, 1200, 1400, 1700, 2000, 2350, 2750, 3150, 3500];
    COSTS[usize::try_from(done).unwrap_or(0).min(COSTS.len() - 1)]
}

/// Whether two readings are of the same roll. A stat line can be lost and a digit misread, but
/// two rolls of one weapon never share all their stats with their values: a locked trait keeps
/// one, and the others change.
pub fn same_roll(a: &[Graded], b: &[Graded]) -> bool {
    let (few, many) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut off = 0;
    for f in few {
        let Some(m) = many.iter().find(|m| m.stat == f.stat && m.negative == f.negative) else { return false };
        // By size: a reading keeps the card's sign, a roll from the inventory has none.
        off += usize::from((m.value.abs() - f.value.abs()).abs() > 0.15);
    }
    !few.is_empty() && (off == 0 || (off == 1 && few.len() >= 3))
}

/// How often the held riven with these stats was cycled, when the inventory was read.
pub fn cycles_of(catalog: &Catalog, inv: Option<&Inventory>, weapon: &str, stats: &[Graded]) -> Option<i64> {
    owned(catalog, inv).rows.iter().find(|o| o.weapon == weapon && same_roll(&o.stats, stats)).map(|o| o.rerolls)
}

// ------------------------------------------------------------------ traded prices

const RIVEN_API: &str = "https://api.warframestat.us/{platform}/rivens";
const MARKET_MAX_AGE: f64 = 6.0 * 3600.0;
const REFRESH_FAIL_COOLDOWN: f64 = 60.0;

const DOTS: [&str; 6] = ["", "●○○○○", "●●○○○", "●●●○○", "●●●●○", "●●●●●"];

#[derive(Clone)]
struct CachedRivens {
    fetched: f64,
    data: std::sync::Arc<serde_json::Map<String, Value>>,
}

#[derive(Default)]
struct RivenCacheState {
    by_platform: std::collections::HashMap<Platform, CachedRivens>,
    refreshing: std::collections::HashSet<Platform>,
    last_failed: std::collections::HashMap<Platform, f64>,
}

/// One fetch of the traded prices at a time.
static MARKET_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static RIVEN_CACHE: std::sync::LazyLock<Mutex<RivenCacheState>> =
    std::sync::LazyLock::new(|| Mutex::new(RivenCacheState::default()));

fn riven_cache_file(platform: Platform) -> std::path::PathBuf {
    config::dirs().cache.join(format!("rivens_{}.json", platform.as_str()))
}

fn load_cached(platform: Platform) -> Option<CachedRivens> {
    if let Some(entry) = RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner()).by_platform.get(&platform).cloned() {
        return Some(entry);
    }
    let file = riven_cache_file(platform);
    let raw: Value = config::read_json(&file).or_else(|| {
        // Legacy single-file cache was PC-only before per-platform files existed.
        (platform == Platform::Pc).then(|| config::read_json(&config::dirs().cache.join("rivens.json"))).flatten()
    })?;
    if raw.get("platform").and_then(Value::as_str).is_some_and(|p| p != platform.as_str()) {
        return None;
    }
    let entry = CachedRivens {
        fetched: raw["t"].as_f64().unwrap_or(0.0),
        data: std::sync::Arc::new(raw["data"].as_object().cloned().unwrap_or_default()),
    };
    RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner()).by_platform.insert(platform, entry.clone());
    Some(entry)
}

fn claim_background_refresh(state: &mut RivenCacheState, platform: Platform, time: f64) -> bool {
    if state.refreshing.contains(&platform) {
        return false;
    }
    if state.last_failed.get(&platform).is_some_and(|&t| time - t < REFRESH_FAIL_COOLDOWN) {
        return false;
    }
    state.refreshing.insert(platform);
    true
}

/// {weapon name: {unrolled: {...}, rerolled: {...}}} of traded riven prices, cached 6 h.
pub async fn market(platform: Platform) -> (std::sync::Arc<serde_json::Map<String, Value>>, Option<String>) {
    let _guard = MARKET_LOCK.lock().await;
    let cached = tokio::task::spawn_blocking(move || load_cached(platform)).await.ok().flatten();
    if let Some(c) = &cached {
        if now() - c.fetched < MARKET_MAX_AGE {
            return (std::sync::Arc::clone(&c.data), None);
        }
    }
    let url = RIVEN_API.replace("{platform}", platform.as_str());
    match net::get_json(&url, &[], Duration::from_secs(25)).await {
        Ok(raw) => {
            let mut data = serde_json::Map::new();
            for group in raw.as_object().into_iter().flat_map(|o| o.values()) {
                for (weapon, kinds) in group.as_object().into_iter().flatten() {
                    if kinds.is_object() {
                        data.insert(weapon.clone(), kinds.clone());
                    }
                }
            }
            let fetched = now();
            let data = std::sync::Arc::new(data);
            let saved = json!({"t": fetched, "platform": platform.as_str(), "data": &*data});
            let _ = tokio::task::spawn_blocking(move || config::write_json(&riven_cache_file(platform), &saved)).await;
            let mut state = RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            state.by_platform.insert(platform, CachedRivens { fetched, data: std::sync::Arc::clone(&data) });
            state.last_failed.remove(&platform);
            (data, None)
        }
        Err(e) => {
            RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner()).last_failed.insert(platform, now());
            (cached.map(|c| c.data).unwrap_or_default(), Some(format!("Riven prices unavailable: {e}")))
        }
    }
}

/// What `weapon`'s rivens sold for lately, from the cached prices (whatever their age; a stale
/// copy is refreshed in the background, so a riven read never waits for it).
/// What rivens for a weapon sold for lately (api.warframestat.us), unrolled and rerolled.
#[derive(Clone, Debug, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Traded {
    pub unrolled: Option<RivenPrices>,
    pub rerolled: Option<RivenPrices>,
}

#[derive(Clone, Debug, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RivenPrices {
    #[ts(type = "number | null")]
    pub median: Option<serde_json::Number>,
    #[ts(type = "number | null")]
    pub avg: Option<serde_json::Number>,
    #[ts(type = "number | null")]
    pub min: Option<serde_json::Number>,
    #[ts(type = "number | null")]
    pub max: Option<serde_json::Number>,
    /// How many sold.
    #[ts(type = "number | null")]
    pub pop: Option<serde_json::Number>,
}

/// The prices of one kind (`unrolled`, `rerolled`) from warframestat's entry, if it has any.
fn riven_prices(v: &Value) -> Option<RivenPrices> {
    let o = v.as_object().filter(|o| !o.is_empty())?;
    let n = |k: &str| o.get(k).and_then(Value::as_number).cloned();
    Some(RivenPrices { median: n("median"), avg: n("avg"), min: n("min"), max: n("max"), pop: n("pop") })
}

pub fn traded(weapon: &str, platform: Platform) -> Option<Traded> {
    let cached = load_cached(platform);
    let stale = cached.as_ref().is_none_or(|c| now() - c.fetched >= MARKET_MAX_AGE);
    if stale && !net::offline() {
        let should_spawn = {
            let mut state = RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            claim_background_refresh(&mut state, platform, now())
        };
        if should_spawn {
            struct RefreshGuard(Platform);
            impl Drop for RefreshGuard {
                fn drop(&mut self) {
                    RIVEN_CACHE.lock().unwrap_or_else(|e| e.into_inner()).refreshing.remove(&self.0);
                }
            }
            let guard = RefreshGuard(platform);
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => {
                    runtime.spawn(async move {
                        let _guard = guard;
                        let _ = market(platform).await;
                    });
                }
                // Outside the engine (`replay`): no refresh, the cache will do.
                Err(_) => drop(guard),
            }
        }
    }
    let cached = cached?;
    let p = traded_names(weapon).into_iter().find_map(|n| cached.data.get(n))?.clone();
    let (unrolled, rerolled) = (riven_prices(&p["unrolled"]), riven_prices(&p["rerolled"]));
    (unrolled.is_some() || rerolled.is_some()).then_some(Traded { unrolled, rerolled })
}

/// A weapon that takes a riven, with what its rivens sold for.
#[derive(Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct RivenRow {
    pub name: String,
    pub category: String,
    pub image: Option<String>,
    pub disposition: f64,
    pub dots: Option<i64>,
    pub dot_str: &'static str,
    pub unrolled: Option<RivenPrices>,
    pub rerolled: Option<RivenPrices>,
}

/// Every weapon that takes a riven, with its traded riven prices (`market`).
pub fn rows(catalog: &Catalog, prices: &serde_json::Map<String, Value>) -> Vec<RivenRow> {
    // Two entries of one name are one weapon to the player; the first is the one looked up by name.
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<(f64, RivenRow)> = catalog
        .items
        .values()
        .filter_map(|it| {
            let dispo = it.disposition.filter(|d| *d != 0.0).filter(|_| seen.insert(it.name.to_lowercase()))?;
            let p = traded_names(&it.name).into_iter().find_map(|n| prices.get(n)).cloned().unwrap_or(Value::Null);
            let dots = it.dispo_dots.unwrap_or(0) as usize;
            Some((
                py_round(dispo, 3),
                RivenRow {
                    name: it.name.clone(),
                    category: it.category.clone(),
                    image: crate::gamedata::image_url(it.image.as_deref()),
                    disposition: py_round(dispo, 3),
                    dots: it.dispo_dots,
                    dot_str: DOTS.get(dots).copied().unwrap_or(""),
                    unrolled: riven_prices(&p["unrolled"]),
                    rerolled: riven_prices(&p["rerolled"]),
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|(_, v)| v).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misread_is_the_same_roll_and_a_locked_trait_is_not() {
        let g = |stat, value: f64| Graded {
            stat,
            value,
            centre: 0.0,
            deviation: 0.0,
            grade: "B",
            negative: false,
            inverted: false,
            printed: String::new(),
            out_of_range: false,
            sign_conflict: false,
        };
        let roll = [g("Damage", 220.3), g("Multishot", 101.6), g("Zoom", 50.0)];
        assert!(same_roll(&roll, &roll[..2]), "a lost line");
        assert!(same_roll(&roll, &[g("Damage", 220.3), g("Multishot", 107.6), g("Zoom", 50.0)]), "a misread digit");
        assert!(!same_roll(&roll, &[g("Damage", 220.3), g("Status Duration", 110.4), g("Ammo Maximum", 37.1)]));
        assert!(!same_roll(&roll, &[g("Damage", 220.3), g("Multishot", 95.0), g("Zoom", 61.0)]));
        assert!(!same_roll(&roll, &[]));
    }

    #[test]
    fn cycling_gets_dearer_up_to_the_tenth() {
        assert_eq!([0, 1, 4, 9, 40].map(cycle_cost), [900, 1000, 1700, 3500, 3500]);
    }

    fn weapon(class: &str, dispo: f64) -> Item {
        Item { riven_class: class.into(), disposition: Some(dispo), ..Item::default() }
    }

    #[test]
    fn every_stat_has_a_market_slug() {
        let slugs: std::collections::HashSet<_> = STATS.iter().map(|s| market_slug(s.name).expect(s.name)).collect();
        assert_eq!(slugs.len(), STATS.len());
    }

    #[test]
    fn every_tag_names_a_stat_and_every_stat_has_a_tag() {
        for t in TAGS {
            assert!(stat(t.1).is_some(), "{} points at unknown stat {}", t.0, t.1);
        }
        for s in STATS {
            assert!(TAGS.iter().any(|t| t.1 == s.name), "no tag for {}", s.name);
        }
    }

    #[test]
    fn owned_rivens_are_graded_from_their_stored_rolls() {
        let mut cat = Catalog::default();
        let mut it = weapon("rifle", 1.0);
        it.name = "Torid".into();
        cat.items.insert("/Torid".into(), it);
        let roll = |t: &str, r: f64| (t.to_string(), r);
        let mut inv = Inventory::default();
        assert!(!owned(&cat, Some(&inv)).known, "saved before rivens were kept");
        let riven = RivenRoll {
            weapon: "/Torid".into(),
            rank: 0,
            positives: vec![
                roll("WeaponCritChanceMod", 0.2),
                roll("WeaponDamageAmountMod", 1.0),
                roll("WeaponFireIterationsMod", 0.5),
            ],
            negatives: vec![roll("WeaponRecoilReductionMod", 0.0)],
            ..RivenRoll::default()
        };
        let unknown = RivenRoll { weapon: "/Nope".into(), ..riven.clone() };
        inv.rivens = Some(vec![riven, unknown]);
        inv.upgrades = Some([(format!("/Lotus{UID_PART}LotusRifleRandomModRare"), vec![0, 0, 0])].into());
        inv.counts.insert(format!("/Lotus{UID_PART}RawRifleRandomMod"), 2);
        let o = owned(&cat, Some(&inv));
        assert_eq!((o.known, o.veiled, o.unreadable, o.rows.len()), (true, 3, 1, 1));
        let r = &o.rows[0];
        assert_eq!(r.name, "Visi-saticron", "the best roll names it first");
        // Damage 165 x 0.9375 x 1.1, the best roll; multishot 90 x 0.9375, the middle one.
        assert_eq!(r.stats[1].printed, "+170.2%");
        assert_eq!(r.stats[1].grade, "A+");
        assert_eq!(r.stats[2].printed, "+84.4%");
        // The smallest negative is the best, and worse recoil is printed as an increase.
        assert_eq!((r.stats[3].grade, r.stats[3].printed.as_str()), ("A+", "+60.8%"));
        assert!(r.stats.iter().all(|g| !g.out_of_range && !g.sign_conflict));

        // The same riven, read off its card at one decimal, is found again with its cycles.
        inv.rivens.as_mut().unwrap()[0].rerolls = 7;
        let it = &cat.items["/Torid"];
        let read = |multishot| {
            [("Damage", 170.2, false), ("Multishot", multishot, false), ("Recoil", 60.8, true)]
                .map(|(s, v, n)| grade_roll(it, s, v, 3, 1, n).unwrap())
        };
        assert_eq!(cycles_of(&cat, Some(&inv), "Torid", &read(84.4)), Some(7));
        assert_eq!(cycles_of(&cat, Some(&inv), "Tigris", &read(84.4)), None);
        assert_eq!(cycles_of(&cat, None, "Torid", &read(84.4)), None);
    }

    #[test]
    fn a_low_rank_card_grades_like_the_same_card_at_the_highest() {
        let w = weapon("rifle", 1.0);
        // Damage 165 x 0.9375 at rank 8 is 154.7%; at rank 0 a ninth of it, printed 17.2%.
        let g = grade_scaled(&w, "Damage", 17.2, 3, 1, false, rank_scale(0)).unwrap();
        assert!(g.deviation.abs() < 0.5 && !g.out_of_range, "{}", g.deviation);
        assert_eq!(g.printed, "+154.8%");
        // Punch through 2.7 x 0.9375 x 1.1 at rank 0 is 0.309 m, printed 0.3: rounding, not an error.
        assert!(!grade_scaled(&w, "Punch Through", 0.3, 3, 1, false, rank_scale(0)).unwrap().out_of_range);
    }

    #[test]
    fn a_variant_is_traded_as_its_base_weapon() {
        assert_eq!(traded_names("Boltor Prime"), ["Boltor Prime", "Boltor"]);
        assert_eq!(traded_names("Kuva Bramma"), ["Kuva Bramma", "Bramma"]);
        assert_eq!(traded_names("Torid"), ["Torid"]);
    }

    #[test]
    fn table_is_complete_and_unique() {
        assert_eq!(STATS.len(), 50);
        assert_eq!(STATS.iter().filter(|s| s.spliced).count(), 18);
        for (i, s) in STATS.iter().enumerate() {
            assert!(STATS[i + 1..].iter().all(|o| o.name != s.name), "duplicate {}", s.name);
        }
        for (_, name) in WORDING {
            assert!(stat(name).is_some(), "wording points at unknown stat {name}");
        }
        for s in STATS {
            assert!(WORDING.iter().any(|(_, n)| n == &s.name), "no wording reads {}", s.name);
        }
    }

    #[test]
    fn a_centre_roll_grades_b_plus() {
        let w = weapon("pistol", 1.2);
        // Damage on a pistol: 219.6 base, 3 positives + 1 negative -> 0.9375.
        let centre = 219.6 * 1.2 * 0.9375;
        let g = grade_roll(&w, "Damage", centre, 3, 1, false).unwrap();
        assert_eq!(g.grade, "B+");
        assert!(g.deviation.abs() < 1e-9 && !g.out_of_range && !g.sign_conflict);
    }

    #[test]
    fn negatives_grade_better_when_smaller() {
        let w = weapon("rifle", 1.0);
        let centre = 59.99 * 0.75; // Zoom, 3+1 malus
        let small = grade_roll(&w, "Zoom", -centre * 0.92, 3, 1, true).unwrap();
        assert_eq!(small.grade, "A+");
        let big = grade_roll(&w, "Zoom", -centre * 1.08, 3, 1, true).unwrap();
        assert_eq!(big.grade, "C-");
    }

    #[test]
    fn zero_negatives_use_their_own_multiplier() {
        // 3+0 uses 0.75, not the 3+1 multiplier 0.9375.
        let w = weapon("rifle", 1.0);
        let g = grade_roll(&w, "Multishot", 90.0 * 0.75, 3, 0, false).unwrap();
        assert_eq!(g.grade, "B+");
    }

    #[test]
    fn a_missing_stat_line_is_inferred_from_the_values() {
        // A Latron (disposition 1.4), a 3+0 roll; OCR lost "+57.5% Magazine Capacity".
        let w = weapon("rifle", 1.4);
        let read = [("Ammo Maximum", 56.9, false), ("Critical Chance", 167.4, false)];
        assert_eq!(infer_counts(&w, &read), (3, 0, 1));
        let all =
            [("Ammo Maximum", 56.9, false), ("Critical Chance", 167.4, false), ("Magazine Capacity", 57.5, false)];
        assert_eq!(infer_counts(&w, &all), (3, 0, 0));
        // Readings that fit no count keep the read one (and stay flagged out of range).
        assert_eq!(infer_counts(&w, &[("Ammo Maximum", 500.0, false), ("Critical Chance", 1.0, false)]), (2, 0, 0));
    }

    #[test]
    fn out_of_range_and_sign_conflicts_are_flagged() {
        let w = weapon("melee", 1.0);
        assert!(grade_roll(&w, "Damage", 500.0, 2, 0, false).unwrap().out_of_range);
        assert!(grade_roll(&w, "Damage", -20.0, 2, 1, true).unwrap().sign_conflict);
        assert!(!grade_roll(&weapon("rifle", 1.0), "Damage", -80.0, 2, 1, true).unwrap().sign_conflict, "guns can");
        assert!(grade_roll(&w, "Multishot", 50.0, 2, 0, false).is_none(), "melee cannot roll multishot");
    }

    #[test]
    fn rolls_shown_rounded_are_not_out_of_range() {
        // Melee range, 2+1, a negative: centre 1.94 x 1.2 x 0.495 = 1.15236 m, window
        // 1.037-1.268 m. A real -1.04 m roll is printed "-1.0m".
        let w = weapon("melee", 1.2);
        assert!(!grade_roll(&w, "Range", -1.0, 2, 1, true).unwrap().out_of_range);
        // Faction damage, 2+1, a positive: centre 45 x 1.2 x 1.2375 = 66.825%, window up to
        // 73.51%. A real 73.5% roll is printed to two places, "x1.74", and read as 74%.
        assert!(!grade_roll(&weapon("rifle", 1.2), "Damage to Grineer", 74.0, 2, 1, false).unwrap().out_of_range);
        // A genuinely wrong reading still is.
        assert!(grade_roll(&w, "Range", -1.4, 2, 1, true).unwrap().out_of_range);
    }

    #[test]
    fn stats_not_read_are_counted_when_the_read_count_fits() {
        // One positive read off a 2+0 riven: the second line was lost.
        let w = weapon("rifle", 1.2);
        let centre = |stat: &str| stat_table(&w, 2, 0).into_iter().find(|r| r.stat == stat).unwrap().centre;
        let read = [("Damage", centre("Damage"), false)];
        assert_eq!(infer_counts(&w, &read), (2, 0, 1));
    }

    #[test]
    fn riven_cache_is_separated_by_platform_and_deduplicates_refreshes() {
        assert_ne!(riven_cache_file(Platform::Pc), riven_cache_file(Platform::Ps4));
        let mut st = RivenCacheState::default();
        assert!(claim_background_refresh(&mut st, Platform::Pc, 100.0));
        assert!(!claim_background_refresh(&mut st, Platform::Pc, 100.0), "already in flight");
        assert!(claim_background_refresh(&mut st, Platform::Ps4, 100.0), "other platform allowed");
        st.refreshing.remove(&Platform::Pc);
        st.last_failed.insert(Platform::Pc, 100.0);
        assert!(!claim_background_refresh(&mut st, Platform::Pc, 120.0), "still in failure cooldown");
        assert!(claim_background_refresh(&mut st, Platform::Pc, 161.0), "cooldown elapsed");
    }
}
