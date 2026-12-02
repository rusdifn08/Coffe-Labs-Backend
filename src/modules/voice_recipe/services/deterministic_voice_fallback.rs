use regex::Regex;

use crate::modules::voice_recipe::{
    dto::{RawLlmRecipeOutput, VoiceSearchIntentDto},
    stt_glossary::{canonicalize_method, post_correct_coffee_transcript},
};

pub fn detect_is_search_intent(transcript: &str, requested_mode: Option<&str>) -> bool {
    match requested_mode.unwrap_or("auto").trim().to_ascii_lowercase().as_str() {
        "search" | "search_analyze" | "analyze" => return true,
        "create" | "create_recipe" => return false,
        _ => {}
    }
    let low = transcript.to_ascii_lowercase();
    let search_cues = [
        "cari", "carikan", "analisis", "analisa", "dominan", "mana yang", "resep apa",
        "rekomendasi", "yang pakai", "yang pake", "pakai biji", "rasa ", "resep yang ",
    ];
    let create_cues = ["buat resep", "bikin resep", "blooming", "tuang pertama", "tuangan"];
    let has_search = search_cues.iter().any(|c| low.contains(c));
    let has_create = create_cues.iter().any(|c| low.contains(c));
    has_search && !has_create
}

fn extract_first_number(pattern: &str, text: &str) -> Option<f32> {
    let re = Regex::new(pattern).ok()?;
    let caps = re.captures(text)?;
    caps.get(1)?.as_str().replace(',', ".").parse::<f32>().ok()
}

pub fn build_deterministic_recipe_output(transcript: &str) -> RawLlmRecipeOutput {
    let clean = post_correct_coffee_transcript(transcript);
    let low = clean.to_ascii_lowercase();
    let (method_id, display_name, _) = canonicalize_method(&clean);

    let dose = extract_first_number(r"(?i)(\d+(?:[.,]\d+)?)\s*(?:gram|gr|g\b)", &clean);
    let ratio = extract_first_number(r"(?i)1\s*(?:banding|:)\s*(\d+(?:[.,]\d+)?)", &clean);
    let temp = extract_first_number(r"(?i)(\d{2})\s*(?:derajat|°c|\bc\b|celsius)", &clean)
        .map(|v| v.round() as i16);
    let mins = extract_first_number(r"(?i)(\d+)\s*menit", &clean).unwrap_or(0.0);
    let secs = extract_first_number(r"(?i)(\d+)\s*detik", &clean).unwrap_or(0.0);
    let total_dur = if mins > 0.0 || secs > 0.0 {
        Some((mins * 60.0 + secs).round() as i32)
    } else {
        None
    };

    let (bean_name, bean_origin, bean_process) = infer_bean_details(&low);
    let mut notes = Vec::new();
    if bean_process.contains("Wine") {
        notes.extend(["Winey".into(), "Berry".into(), "Sweet Finish".into()]);
    } else if low.contains("asam") || bean_name.contains("Ethiopia") || bean_name.contains("Kintamani") {
        notes.extend(["Citrus".into(), "Floral".into(), "Jasmine".into()]);
    } else {
        notes.extend(["Caramel".into(), "Dark Chocolate".into()]);
    }

    RawLlmRecipeOutput {
        title: Some(format!("{display_name} • {bean_name}")),
        method_id: Some(method_id.into()),
        bean_name: Some(bean_name),
        bean_origin: Some(bean_origin),
        bean_process: Some(bean_process),
        tasting_notes: notes,
        coffee_dose_g: dose,
        declared_ratio: ratio,
        water_total_ml: None,
        ice_grams: if method_id == "japanese_iced" { Some(90.0) } else { None },
        primary_temp_c: temp,
        target_grind_microns: None,
        grind_label: None,
        target_duration_sec: total_dur,
        pour_steps: vec![],
        notes: Some(format!("Resep otomatis dari perintah: \"{clean}\"")),
        assumed_fields: vec![],
    }
}

pub fn build_deterministic_search_intent(transcript: &str) -> VoiceSearchIntentDto {
    let clean = post_correct_coffee_transcript(transcript);
    let low = clean.to_ascii_lowercase();

    let dominant_flavor = if low.contains("asam") || low.contains("acidity") || low.contains("citrus") || low.contains("segar") || low.contains("fruity") {
        Some("ASAM".into())
    } else if low.contains("manis") || low.contains("sweet") || low.contains("karamel") || low.contains("caramel") || low.contains("fruity") {
        Some("MANIS".into())
    } else if low.contains("tebal") || low.contains("body") || low.contains("creamy") || low.contains("pahit") || low.contains("bold") || low.contains("coklat") {
        Some("BODY_TEBAL".into())
    } else if low.contains("floral") || low.contains("teh") || low.contains("tea") || low.contains("clean") || low.contains("ringan") {
        Some("CLEAN_FLORAL".into())
    } else {
        None
    };

    let bean_catalog = [
        "gayo wine", "gayo", "aceh", "malabar", "kintamani", "bali", "toraja",
        "flores", "kerinci", "ethiopia", "kenya", "geisha", "gesha", "panama", "colombia", "brazil",
    ];
    let bean_keywords: Vec<String> = bean_catalog
        .iter()
        .filter(|b| low.contains(**b))
        .map(|b| b.to_string())
        .collect();

    let proc_catalog = ["wine", "natural", "anaerobic", "washed", "honey", "wet hulled"];
    let process_keywords: Vec<String> = proc_catalog
        .iter()
        .filter(|p| low.contains(**p))
        .map(|p| p.to_string())
        .collect();

    let method_catalog = [
        "v60", "kalita", "aeropress", "origami", "chemex", "espresso",
        "cold brew", "japanese", "moka", "french press", "vietnam", "syphon", "switch",
    ];
    let method_keywords: Vec<String> = method_catalog
        .iter()
        .filter(|m| low.contains(**m))
        .map(|m| m.to_string())
        .collect();

    let temp_preference = if low.contains("dingin") || low.contains("es ") || low.contains("iced") || low.contains("cold") {
        Some("ICED".into())
    } else if low.contains("panas") || low.contains("hot") {
        Some("HOT".into())
    } else {
        None
    };

    VoiceSearchIntentDto {
        intent_type: "SEARCH_AND_ANALYZE".into(),
        cleaned_transcript: clean.clone(),
        dominant_flavor: dominant_flavor.clone(),
        bean_keywords,
        process_keywords,
        method_keywords,
        temp_preference,
        strength: None,
        max_duration_sec: None,
        summary_id: match dominant_flavor.as_deref() {
            Some("ASAM") => "Menganalisis & mencari resep dengan karakter keasaman (acidity) cerah.".into(),
            Some("MANIS") => "Menganalisis & mencari resep dengan karakter manis & seimbang.".into(),
            Some("BODY_TEBAL") => "Menganalisis & mencari resep ber-body tebal, creamy & bold.".into(),
            Some("CLEAN_FLORAL") => "Menganalisis & mencari resep clean, floral & tea-like.".into(),
            _ => format!("Menganalisis seluruh katalog resep sesuai perintah: \"{clean}\"."),
        },
    }
}

fn infer_bean_details(low: &str) -> (String, String, String) {
    if low.contains("gayo wine") {
        ("Aceh Gayo Wine".into(), "Aceh Tengah, Indonesia".into(), "Wine Process".into())
    } else if low.contains("gayo") {
        ("Aceh Gayo Specialty".into(), "Aceh, Indonesia".into(), "Semi Washed".into())
    } else if low.contains("malabar") {
        ("Java Malabar".into(), "Jawa Barat, Indonesia".into(), "Natural".into())
    } else if low.contains("kintamani") {
        ("Bali Kintamani".into(), "Bali, Indonesia".into(), "Full Washed".into())
    } else if low.contains("ethiopia") || low.contains("guji") || low.contains("yirgacheffe") {
        ("Ethiopia Guji".into(), "Ethiopia".into(), "Washed".into())
    } else if low.contains("geisha") || low.contains("gesha") {
        ("Panama Boquete Geisha".into(), "Panama".into(), "Washed".into())
    } else if low.contains("toraja") {
        ("Sulawesi Toraja".into(), "Sulawesi Selatan, Indonesia".into(), "Washed".into())
    } else {
        ("Arabika Single Origin".into(), "Indonesia / Nusantara".into(), "Washed".into())
    }
}
