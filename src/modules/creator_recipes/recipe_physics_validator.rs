use crate::modules::{
    chat::services::moderation_normalizer::contains_multilingual_profanity,
    creator_recipes::{dto::PublishCreatorRecipeDto, error::CreatorRecipeError},
};

pub fn validate_recipe_physics(req: &PublishCreatorRecipeDto) -> Result<f32, CreatorRecipeError> {
    if req.title.trim().chars().count() < 3 || req.title.trim().chars().count() > 140 {
        return Err(CreatorRecipeError::PhysicsValidation(
            "Judul resep harus antara 3 hingga 140 karakter.".into(),
        ));
    }
    if contains_multilingual_profanity(&req.title)
        || contains_multilingual_profanity(&req.subtitle_tagline)
        || contains_multilingual_profanity(&req.creator_story_notes)
    {
        return Err(CreatorRecipeError::PhysicsValidation(
            "Resep mengandung kata yang tidak pantas.".into(),
        ));
    }
    if !(5.0..=250.0).contains(&req.coffee_dose_g) {
        return Err(CreatorRecipeError::PhysicsValidation(
            "Dosis kopi harus antara 5 g hingga 250 g.".into(),
        ));
    }
    if !(15.0..=3000.0).contains(&req.water_total_ml) {
        return Err(CreatorRecipeError::PhysicsValidation(
            "Total air harus antara 15 ml hingga 3000 ml.".into(),
        ));
    }
    if !(4..=100).contains(&req.primary_temp_c)
        || req.secondary_temp_c.is_some_and(|t| !(4..=100).contains(&t))
    {
        return Err(CreatorRecipeError::PhysicsValidation(
            "Suhu air seduhan harus antara 4°C hingga 100°C.".into(),
        ));
    }

    let ratio = (req.water_total_ml + req.ice_grams.max(0.0)) / req.coffee_dose_g;
    let arch = req.archetype.trim().to_ascii_uppercase();
    let (r_min, r_max) = match arch.as_str() {
        "ESPRESSO" => (1.0f32, 4.5f32),
        "COLD_BREW" => (4.0, 16.0),
        "STEEP_RELEASE" => (8.0, 20.0),
        _ => (10.0, 22.0),
    };
    if ratio < r_min || ratio > r_max {
        return Err(CreatorRecipeError::PhysicsValidation(format!(
            "Rasio kopi:air (1:{ratio:.1}) di luar batas fisika metode {arch} ({r_min}..{r_max})."
        )));
    }

    if !req.pour_steps.is_empty() {
        let mut prev_end = 0i32;
        let mut step_water_sum = 0.0f32;
        for step in &req.pour_steps {
            if step.start_sec < 0 || step.end_sec <= step.start_sec || step.start_sec < prev_end {
                return Err(CreatorRecipeError::PhysicsValidation(
                    "Waktu antar tahapan tuang harus berurutan menaik.".into(),
                ));
            }
            prev_end = step.end_sec;
            step_water_sum += step.pour_ml.max(0.0);
        }
        if prev_end > req.target_duration_sec + 30 {
            return Err(CreatorRecipeError::PhysicsValidation(
                "Durasi step melebihi target waktu selesai resep (+30 detik toleransi).".into(),
            ));
        }
        if matches!(arch.as_str(), "POUR_OVER" | "PERCOLATION")
            && (step_water_sum - req.water_total_ml).abs() > 5.0
        {
            return Err(CreatorRecipeError::PhysicsValidation(format!(
                "Jumlah air semua step ({step_water_sum:.0} ml) harus sama dengan Total Air ({:.0} ml, toleransi ±5 ml).",
                req.water_total_ml
            )));
        }
    }
    Ok(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::creator_recipes::dto::PourStepInputDto;

    fn base_v60_recipe() -> PublishCreatorRecipeDto {
        PublishCreatorRecipeDto {
            title: "V60 Malabar Bright".into(),
            subtitle_tagline: "Balanced & Floral".into(),
            method_id: "hario_v60".into(),
            method_display_name: "Hario V60".into(),
            archetype: "POUR_OVER".into(),
            coffee_dose_g: 20.0,
            water_total_ml: 300.0,
            ice_grams: 0.0,
            primary_temp_c: 93,
            secondary_temp_c: None,
            target_grind_microns: 660,
            grind_label: "Medium-Fine".into(),
            target_duration_sec: 180,
            pour_steps: vec![
                PourStepInputDto {
                    step_num: 1,
                    title: "Blooming".into(),
                    start_sec: 0,
                    end_sec: 45,
                    pour_ml: 60.0,
                    temp_c: Some(93),
                    technique: "Spiral".into(),
                    instruction_id: "Basahi merata".into(),
                    tts_cue_text: "Mulai blooming".into(),
                },
                PourStepInputDto {
                    step_num: 2,
                    title: "Main Pour".into(),
                    start_sec: 45,
                    end_sec: 165,
                    pour_ml: 240.0,
                    temp_c: Some(93),
                    technique: "Center".into(),
                    instruction_id: "Tuang hingga 300ml".into(),
                    tts_cue_text: "Lanjut tuang utama".into(),
                },
            ],
            recommended_roast_levels: vec!["Light".into()],
            recommended_processes: vec!["Washed".into()],
            flavor_profile_notes: vec!["Floral".into()],
            flavor_radar_scores: None,
            creator_story_notes: "Resep juara lokal.".into(),
            share_to_social_coffee: true,
            publish_to_world_recipes: true,
        }
    }

    #[test]
    fn validator_accepts_valid_v60_and_rejects_impossible_physics() {
        let valid = base_v60_recipe();
        assert_eq!(validate_recipe_physics(&valid).ok(), Some(15.0));

        let mut bad_ratio = base_v60_recipe();
        bad_ratio.coffee_dose_g = 100.0; // 1:3 impossible for V60
        assert!(validate_recipe_physics(&bad_ratio).is_err());

        let mut bad_mass = base_v60_recipe();
        bad_mass.pour_steps[1].pour_ml = 40.0; // total step = 100ml vs 300ml total
        assert!(validate_recipe_physics(&bad_mass).is_err());
    }
}
