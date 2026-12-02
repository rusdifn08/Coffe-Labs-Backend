pub const COFFEE_WHISPER_PROMPT: &str = "Resep seduh kopi specialty Indonesia: Hario V60, Kalita Wave, AeroPress, Origami, Chemex, Clever Dripper, French Press, Moka Pot, Vietnam Drip, Cold Brew, Japanese Iced, Espresso, Syphon, Turkish. Biji: Aceh Gayo, Gayo Wine, Malabar Wine, Kintamani, Toraja, Flores Bajawa, Kerinci, Ethiopia Geisha, natural, full washed, honey, anaerobic, wet hulled. Teknik: blooming, pour, spiral pour, center pour, pulse pour, Rao swirl, drawdown, bypass, rasio 1 banding 15, gram, mili, derajat Celcius, detik, menit, clicks Comandante, Timemore, 1Zpresso.";

const PHONETIC_REPLACEMENTS: &[(&str, &str)] = &[
    ("visi 60", "V60"),
    ("v 60", "V60"),
    ("hario v 60", "Hario V60"),
    ("pi 60", "V60"),
    ("bluming", "blooming"),
    ("bloomin", "blooming"),
    ("blumming", "blooming"),
    ("kalita wef", "Kalita Wave"),
    ("kalita wave", "Kalita Wave"),
    ("aeropres", "AeroPress"),
    ("aero press", "AeroPress"),
    ("chemeks", "Chemex"),
    ("kemeks", "Chemex"),
    ("kold bru", "Cold Brew"),
    ("cold brew", "Cold Brew"),
    ("mokapot", "Moka Pot"),
    ("moka pot", "Moka Pot"),
    ("sifon", "Syphon"),
    ("gayo wain", "Gayo Wine"),
    ("gayo wine", "Gayo Wine"),
    ("malabar wain", "Malabar Wine"),
    ("roswil", "Rao swirl"),
    ("rao swirl", "Rao swirl"),
    ("drodauwn", "drawdown"),
    ("draw down", "drawdown"),
    ("japannis ais", "Japanese Iced"),
    ("japanese ice", "Japanese Iced"),
    ("ekspreso", "Espresso"),
];

pub fn post_correct_coffee_transcript(raw: &str) -> String {
    let mut out = raw.trim().to_string();
    for &(wrong, canonical) in PHONETIC_REPLACEMENTS {
        out = replace_ascii_case_insensitive(&out, wrong, canonical);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn replace_ascii_case_insensitive(text: &str, needle: &str, replacement: &str) -> String {
    let lower_text = text.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    if !lower_text.contains(&lower_needle) {
        return text.to_string();
    }
    let mut result = String::with_capacity(text.len());
    let mut cursor = 0usize;
    while let Some(rel) = lower_text[cursor..].find(&lower_needle) {
        let start = cursor + rel;
        let end = start + lower_needle.len();
        result.push_str(&text[cursor..start]);
        result.push_str(replacement);
        cursor = end;
    }
    result.push_str(&text[cursor..]);
    result
}

pub fn canonicalize_method(raw: &str) -> (&'static str, &'static str, &'static str) {
    let low = post_correct_coffee_transcript(raw).to_ascii_lowercase();
    if low.contains("japanese") || low.contains("iced pour") || low.contains("es kopi filter") {
        ("japanese_iced", "Japanese Iced Pour Over", "POUR_OVER")
    } else if low.contains("switch") || low.contains("hybrid") {
        ("hario_switch", "Hario Switch", "STEEP_RELEASE")
    } else if low.contains("kalita") {
        ("kalita_wave", "Kalita Wave", "POUR_OVER")
    } else if low.contains("origami") {
        ("origami", "Origami Dripper", "POUR_OVER")
    } else if low.contains("chemex") {
        ("chemex", "Chemex", "POUR_OVER")
    } else if low.contains("aeropress") {
        ("aeropress", "AeroPress", "STEEP_RELEASE")
    } else if low.contains("clever") {
        ("clever_dripper", "Clever Dripper", "STEEP_RELEASE")
    } else if low.contains("french press") || low.contains("plunger") {
        ("french_press", "French Press", "IMMERSION")
    } else if low.contains("cold brew") {
        ("cold_brew", "Cold Brew", "COLD_BREW")
    } else if low.contains("vietnam") || low.contains("phin") {
        ("vietnam_drip", "Vietnam Drip (Phin)", "PERCOLATION")
    } else if low.contains("moka") {
        ("moka_pot", "Moka Pot", "PERCOLATION")
    } else if low.contains("syphon") || low.contains("siphon") {
        ("syphon", "Syphon Vacuum", "PERCOLATION")
    } else if low.contains("turkish") || low.contains("cezve") || low.contains("ibrik") {
        ("turkish_cezve", "Turkish Cezve", "IMMERSION")
    } else if low.contains("espresso") || low.contains("latte") || low.contains("cappuccino") || low.contains("kopi susu") {
        ("espresso", "Espresso", "ESPRESSO")
    } else if low.contains("bee house") || low.contains("melitta") {
        ("bee_house", "Bee House Ceramic", "POUR_OVER")
    } else {
        ("hario_v60", "Hario V60", "POUR_OVER")
    }
}

pub fn default_grind_for_method(method_id: &str) -> (i32, &'static str) {
    match method_id {
        "espresso" | "turkish_cezve" => (280, "Fine"),
        "moka_pot" => (380, "Medium-Fine"),
        "aeropress" | "vietnam_drip" => (550, "Medium-Fine"),
        "hario_v60" | "origami" | "japanese_iced" => (650, "Medium-Fine"),
        "kalita_wave" | "bee_house" | "hario_switch" | "syphon" => (700, "Medium"),
        "chemex" | "clever_dripper" => (820, "Medium-Coarse"),
        "french_press" | "cold_brew" => (1050, "Coarse"),
        _ => (650, "Medium-Fine"),
    }
}

pub fn default_temp_for_recipe(method_id: &str, process: &str) -> i16 {
    if method_id == "cold_brew" {
        return 20;
    }
    let p = process.to_ascii_lowercase();
    if p.contains("wine") || p.contains("anaerobic") || p.contains("natural") || p.contains("carbonic") {
        90
    } else if p.contains("honey") || p.contains("dark") {
        91
    } else {
        92
    }
}

pub fn default_steps_for_archetype(
    archetype: &str,
    water_ml: f32,
    dose_g: f32,
) -> Vec<crate::modules::voice_recipe::dto::RawVoicePourStep> {
    use crate::modules::voice_recipe::dto::RawVoicePourStep;
    if archetype == "ESPRESSO" {
        return vec![RawVoicePourStep {
            stage_name: "Ekstraksi 9-Bar".into(),
            water_input_type: "added".into(),
            value_gram: (dose_g * 2.0).round(),
            start_sec: Some(0),
            end_sec: Some(28),
            duration_sec: Some(28),
            technique: "9 Bar Espresso".into(),
            instruction_id: format!("Ekstrak {:.0}g kopi 9 bar 28 detik (~{:.0} ml).", dose_g, dose_g * 2.0),
        }];
    }
    if archetype == "COLD_BREW" {
        return vec![RawVoicePourStep {
            stage_name: "Rendam Dingin (Steep)".into(),
            water_input_type: "added".into(),
            value_gram: water_ml,
            start_sec: Some(0),
            end_sec: Some(43_200),
            duration_sec: Some(43_200),
            technique: "Immersion Steep".into(),
            instruction_id: format!("Tuang {:.0} ml air dingin/ruang, rendam 12 jam di kulkas.", water_ml),
        }];
    }
    let bloom = (dose_g * 3.0).clamp(30.0, water_ml * 0.35).round();
    let mid = ((water_ml - bloom) * 0.55).round();
    let fin = (water_ml - bloom - mid).max(0.0);
    vec![
        RawVoicePourStep {
            stage_name: "Blooming".into(), water_input_type: "added".into(), value_gram: bloom,
            start_sec: Some(0), end_sec: Some(40), duration_sec: Some(40), technique: "Spiral Pour".into(),
            instruction_id: format!("Basahi merata {bloom:.0} ml selama 40 detik."),
        },
        RawVoicePourStep {
            stage_name: "Tuangan Kedua".into(), water_input_type: "added".into(), value_gram: mid,
            start_sec: Some(40), end_sec: Some(85), duration_sec: Some(45), technique: "Circular Pour".into(),
            instruction_id: format!("Tuang perlahan {mid:.0} ml hingga total {:.0} ml.", bloom + mid),
        },
        RawVoicePourStep {
            stage_name: "Tuangan Akhir & Drawdown".into(), water_input_type: "added".into(), value_gram: fin,
            start_sec: Some(85), end_sec: Some(150), duration_sec: Some(65), technique: "Center Pour".into(),
            instruction_id: format!("Selesaikan tuangan {fin:.0} ml hingga total {water_ml:.0} ml."),
        },
    ]
}
