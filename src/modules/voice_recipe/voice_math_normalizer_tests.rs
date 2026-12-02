use super::*;
use crate::modules::voice_recipe::dto::RawVoicePourStep;

#[test]
fn test_1_mixed_added_and_cumulative_with_final_drawdown() {
    let raw = RawLlmRecipeOutput {
        title: Some("V60 Gayo Wine Pagi".into()),
        method_id: Some("hario_v60".into()),
        bean_name: Some("Aceh Gayo Wine".into()),
        bean_origin: Some("Aceh Tengah".into()),
        bean_process: Some("Wine Process".into()),
        tasting_notes: vec!["Berry".into(), "Winey".into()],
        coffee_dose_g: Some(15.0),
        declared_ratio: Some(15.0),
        water_total_ml: Some(225.0),
        ice_grams: None,
        primary_temp_c: Some(90),
        target_grind_microns: Some(650),
        grind_label: Some("Medium-Fine".into()),
        target_duration_sec: Some(150),
        pour_steps: vec![
            RawVoicePourStep {
                stage_name: "Blooming".into(),
                water_input_type: "added".into(),
                value_gram: 45.0,
                start_sec: Some(0),
                end_sec: Some(40),
                duration_sec: Some(40),
                technique: "Spiral".into(),
                instruction_id: String::new(),
            },
            RawVoicePourStep {
                stage_name: "Tuangan Kedua".into(),
                water_input_type: "added".into(),
                value_gram: 100.0,
                start_sec: Some(40),
                end_sec: Some(75),
                duration_sec: Some(35),
                technique: "Circular".into(),
                instruction_id: String::new(),
            },
            RawVoicePourStep {
                stage_name: "Tuangan Akhir".into(),
                water_input_type: "target_cumulative".into(),
                value_gram: 225.0,
                start_sec: Some(75),
                end_sec: Some(115),
                duration_sec: Some(40),
                technique: "Center".into(),
                instruction_id: String::new(),
            },
        ],
        notes: None,
        assumed_fields: vec![],
    };

    let res = normalize_raw_voice_recipe(raw, "V60 Gayo Wine").unwrap();
    assert_eq!(res.pour_steps.len(), 4);
    assert_eq!(res.pour_steps[0].pour_ml, 45.0);
    assert_eq!(res.pour_steps[1].pour_ml, 100.0);
    assert_eq!(res.pour_steps[2].pour_ml, 80.0);
    assert_eq!(res.pour_steps[3].pour_ml, 0.0);
    assert_eq!(res.pour_steps[3].title, "Final Drawdown (Tunggu Tiris)");
    assert_eq!(res.pour_steps[3].start_sec, 115);
    assert_eq!(res.pour_steps[3].end_sec, 150);
    assert_eq!(res.water_total_ml, 225.0);
    assert_eq!(res.brew_ratio, 15.0);
}

#[test]
fn test_2_llm_hallucination_override_added_equals_total() {
    let raw = RawLlmRecipeOutput {
        title: None,
        method_id: Some("hario_v60".into()),
        bean_name: Some("Gayo Wine".into()),
        bean_origin: None,
        bean_process: None,
        tasting_notes: vec![],
        coffee_dose_g: Some(15.0),
        declared_ratio: Some(15.0),
        water_total_ml: None,
        ice_grams: None,
        primary_temp_c: None,
        target_grind_microns: None,
        grind_label: None,
        target_duration_sec: Some(150),
        pour_steps: vec![
            RawVoicePourStep {
                stage_name: "Blooming".into(),
                water_input_type: "added".into(),
                value_gram: 45.0,
                start_sec: Some(0),
                end_sec: Some(40),
                duration_sec: Some(40),
                technique: String::new(),
                instruction_id: String::new(),
            },
            RawVoicePourStep {
                stage_name: "Pour 2".into(),
                water_input_type: "added".into(),
                value_gram: 100.0,
                start_sec: Some(40),
                end_sec: Some(75),
                duration_sec: Some(35),
                technique: String::new(),
                instruction_id: String::new(),
            },
            RawVoicePourStep {
                stage_name: "Pour 3".into(),
                water_input_type: "added".into(), // Wrongly tagged as added!
                value_gram: 225.0,
                start_sec: Some(75),
                end_sec: Some(120),
                duration_sec: Some(45),
                technique: String::new(),
                instruction_id: String::new(),
            },
        ],
        notes: None,
        assumed_fields: vec![],
    };

    let res = normalize_raw_voice_recipe(raw, "V60").unwrap();
    assert_eq!(res.pour_steps[2].pour_ml, 80.0);
    assert_eq!(res.pour_steps[2].cumulative_ml, 225.0);
    assert_eq!(res.water_total_ml, 225.0);
    assert!(!res.math_corrections_applied.is_empty());
}

#[test]
fn test_3_assumed_field_flagging_and_phonetic_fix() {
    let raw = RawLlmRecipeOutput {
        title: None,
        method_id: Some("visi 60".into()),
        bean_name: Some("gayo wain".into()),
        bean_origin: None,
        bean_process: None,
        tasting_notes: vec![],
        coffee_dose_g: Some(15.0),
        declared_ratio: Some(15.0),
        water_total_ml: None,
        ice_grams: None,
        primary_temp_c: None,
        target_grind_microns: None,
        grind_label: None,
        target_duration_sec: None,
        pour_steps: vec![],
        notes: None,
        assumed_fields: vec![],
    };

    let res = normalize_raw_voice_recipe(raw, "resep visi 60 gayo wain").unwrap();
    assert_eq!(res.method_id, "hario_v60");
    assert_eq!(res.bean_name, "Gayo Wine");
    assert_eq!(res.primary_temp_c, 90);
    assert!(res.assumed_fields.contains(&"primary_temp_c".to_string()));
    assert!(res.assumed_fields.contains(&"target_grind_microns".to_string()));
}
