use crate::modules::voice_recipe::{
    dto::{NormalizedVoicePourStep, RawLlmRecipeOutput},
    error::VoiceRecipeError,
    stt_glossary::{
        canonicalize_method, default_grind_for_method, default_steps_for_archetype,
        default_temp_for_recipe, post_correct_coffee_transcript,
    },
};

#[cfg(test)]
#[path = "voice_math_normalizer_tests.rs"]
mod tests;

pub struct NormalizedRecipeCore {
    pub title: String,
    pub method_id: String,
    pub method_display_name: String,
    pub archetype: String,
    pub bean_name: String,
    pub bean_origin: String,
    pub bean_process: String,
    pub tasting_notes: Vec<String>,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    pub ice_grams: f32,
    pub brew_ratio: f32,
    pub primary_temp_c: i16,
    pub target_grind_microns: i32,
    pub grind_label: String,
    pub target_duration_sec: i32,
    pub pour_steps: Vec<NormalizedVoicePourStep>,
    pub notes: String,
    pub assumed_fields: Vec<String>,
    pub math_corrections_applied: Vec<String>,
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|x| x == value) {
        list.push(value.to_string());
    }
}

pub fn normalize_raw_voice_recipe(
    raw: RawLlmRecipeOutput,
    cleaned_transcript: &str,
) -> Result<NormalizedRecipeCore, VoiceRecipeError> {
    let mut assumed = raw.assumed_fields.clone();
    let mut corrections: Vec<String> = Vec::new();
    let method_input = raw.method_id.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(cleaned_transcript);
    let (method_id, method_display_name, archetype) = canonicalize_method(method_input);

    let dose = match raw.coffee_dose_g.filter(|v| (5.0..=250.0).contains(v)) {
        Some(v) => (v * 2.0).round() / 2.0,
        None => {
            push_unique(&mut assumed, "coffee_dose_g");
            if archetype == "ESPRESSO" { 18.0 } else { 15.0 }
        }
    };
    let declared_ratio = raw.declared_ratio.filter(|r| (1.0..=30.0).contains(r)).unwrap_or_else(|| {
        match archetype { "ESPRESSO" => 2.0, "COLD_BREW" => 10.0, _ => 15.0 }
    });
    let ice_grams = raw.ice_grams.unwrap_or(0.0).clamp(0.0, 1000.0);
    let declared_total_water = raw.water_total_ml.filter(|w| (15.0..=3000.0).contains(w)).unwrap_or_else(|| {
        ((dose * declared_ratio) - ice_grams).clamp(15.0, 3000.0).round()
    });

    let raw_steps = if raw.pour_steps.is_empty() {
        push_unique(&mut assumed, "pour_steps");
        default_steps_for_archetype(archetype, declared_total_water, dose)
    } else {
        raw.pour_steps
    };

    let mut cumulative_w = 0.0f32;
    let mut prev_end = 0i32;
    let mut out_steps: Vec<NormalizedVoicePourStep> = Vec::with_capacity(raw_steps.len() + 1);

    for (idx, st) in raw_steps.into_iter().enumerate() {
        let kind = st.water_input_type.trim().to_ascii_lowercase();
        let val = st.value_gram.max(0.0);
        let pour_ml = if kind == "none" || val <= 0.0 {
            0.0
        } else if kind == "target_cumulative" || kind == "cumulative" {
            let delta = (val - cumulative_w).max(0.0);
            cumulative_w = cumulative_w.max(val);
            delta
        } else if cumulative_w > 0.0 && (val - declared_total_water).abs() <= 5.0 && (cumulative_w + val) > declared_total_water + 15.0 {
            let delta = (val - cumulative_w).max(0.0);
            cumulative_w = cumulative_w.max(val);
            corrections.push(format!("Langkah {} dikoreksi ke target kumulatif ({val:.0} ml -> +{delta:.0} ml)", idx + 1));
            delta
        } else {
            cumulative_w += val;
            val
        };

        let start_sec = if idx == 0 { 0 } else { prev_end };
        let end_sec = match (st.end_sec, st.duration_sec) {
            (Some(e), _) if e > start_sec => e,
            (_, Some(d)) if d > 0 => start_sec + d,
            _ => start_sec + if idx == 0 { 40 } else { 30 },
        };
        let duration_sec = (end_sec - start_sec).max(5);
        prev_end = end_sec;

        let title = if st.stage_name.trim().is_empty() {
            if idx == 0 && pour_ml > 0.0 { "Blooming".to_string() } else { format!("Langkah {}", idx + 1) }
        } else {
            post_correct_coffee_transcript(&st.stage_name)
        };
        let technique = if st.technique.trim().is_empty() {
            if idx == 0 { "Spiral Pour".to_string() } else { "Circular Pour".to_string() }
        } else {
            post_correct_coffee_transcript(&st.technique)
        };
        let instr = if st.instruction_id.trim().is_empty() {
            if pour_ml > 0.0 { format!("{title}: tuang {pour_ml:.0} ml (total {cumulative_w:.0} ml) selama {duration_sec} detik.") }
            else { format!("{title}: lanjutkan selama {duration_sec} detik.") }
        } else {
            post_correct_coffee_transcript(&st.instruction_id)
        };
        out_steps.push(NormalizedVoicePourStep {
            step_num: (idx + 1) as i32, title, start_sec, end_sec, duration_sec, pour_ml, cumulative_ml: cumulative_w, technique, instruction_id: instr,
        });
    }

    let water_total_ml = if cumulative_w > 0.0 { cumulative_w } else { declared_total_water };
    let declared_dur = raw.target_duration_sec.unwrap_or(prev_end).max(prev_end);
    if declared_dur > prev_end + 10 && archetype != "COLD_BREW" {
        let dd_dur = declared_dur - prev_end;
        out_steps.push(NormalizedVoicePourStep {
            step_num: (out_steps.len() + 1) as i32,
            title: "Final Drawdown (Tunggu Tiris)".into(),
            start_sec: prev_end,
            end_sec: declared_dur,
            duration_sec: dd_dur,
            pour_ml: 0.0,
            cumulative_ml: water_total_ml,
            technique: "Drawdown".into(),
            instruction_id: format!("Biarkan air turun tiris sempurna hingga menit {:02}:{:02}.", declared_dur / 60, declared_dur % 60),
        });
        prev_end = declared_dur;
    }

    let bean_name = post_correct_coffee_transcript(raw.bean_name.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("Single Origin Pilihan"));
    let bean_process = raw.bean_process.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
        if bean_name.to_ascii_lowercase().contains("wine") { "Wine Process".into() }
        else if bean_name.to_ascii_lowercase().contains("natural") { "Natural".into() }
        else { "Washed".into() }
    });
    let primary_temp_c = match raw.primary_temp_c.filter(|t| (4..=100).contains(t)) {
        Some(t) => t,
        None => {
            push_unique(&mut assumed, "primary_temp_c");
            default_temp_for_recipe(method_id, &bean_process)
        }
    };
    let (def_microns, def_grind_lbl) = default_grind_for_method(method_id);
    let target_grind_microns = match raw.target_grind_microns.filter(|g| (150..=1800).contains(g)) {
        Some(g) => g,
        None => {
            push_unique(&mut assumed, "target_grind_microns");
            def_microns
        }
    };
    let grind_label = raw.grind_label.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| def_grind_lbl.into());
    let brew_ratio = ((water_total_ml + ice_grams) / dose * 10.0).round() / 10.0;
    let title = raw.title.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("{method_display_name} • {bean_name}"));

    Ok(NormalizedRecipeCore {
        title, method_id: method_id.into(), method_display_name: method_display_name.into(), archetype: archetype.into(),
        bean_name, bean_origin: raw.bean_origin.unwrap_or_else(|| "Indonesia / Nusantara".into()), bean_process,
        tasting_notes: if raw.tasting_notes.is_empty() { vec!["Balanced".into(), "Sweet Finish".into()] } else { raw.tasting_notes },
        coffee_dose_g: dose, water_total_ml, ice_grams, brew_ratio, primary_temp_c, target_grind_microns, grind_label,
        target_duration_sec: prev_end.clamp(15, 86_400), pour_steps: out_steps,
        notes: raw.notes.unwrap_or_else(|| "Resep otomatis dibuat & divalidasi oleh Voice-to-Recipe Engine.".into()),
        assumed_fields: assumed, math_corrections_applied: corrections,
    })
}
