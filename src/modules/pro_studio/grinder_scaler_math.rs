use crate::modules::pro_studio::dto::{
    GrinderCatalogDto, ScalePourStepInput, ScaledRecipeDto, TranslatedGrindDto,
};

const DARCY_BED_EXPONENT: f32 = 0.22;
const DRAWDOWN_EXPONENT: f32 = 0.35;

fn round_to_step(val: f32, step: f32) -> f32 {
    let safe_step = if step <= 0.05 { 1.0 } else { step };
    (val / safe_step).round() * safe_step
}

fn format_setting_val(val: f32, step: f32) -> String {
    if (step - 1.0).abs() < 0.01 {
        format!("{}", val.round() as i32)
    } else {
        format!("{val:.1}")
    }
}

pub fn translate_microns_to_grinder_clicks(
    target_microns: i32,
    grinder: &GrinderCatalogDto,
    user_zero_offset: f32,
) -> TranslatedGrindDto {
    let k = grinder.microns_per_click.max(5.0);
    let raw = ((target_microns as f32) - grinder.zero_burr_offset_microns) / k + user_zero_offset;
    let stepped = round_to_step(raw, grinder.click_step)
        .clamp(grinder.min_clicks, grinder.max_clicks);
    let val_str = format_setting_val(stepped, grinder.click_step);
    let short_name = format!("{} {}", grinder.brand_name, grinder.model_name);
    let formatted_pill = format!("{}: {} {}", short_name, val_str, grinder.display_unit);
    TranslatedGrindDto {
        grinder_label: short_name,
        target_microns,
        setting_value: stepped,
        display_unit: grinder.display_unit.clone(),
        formatted_pill,
    }
}

pub fn flavor_bias_temp_delta(bias_mode: &str) -> i16 {
    match bias_mode.trim().to_ascii_uppercase().as_str() {
        "EXTRA_SWEET" | "HEAVY_BODY" => -1,
        "BRIGHT_CLARITY" => 1,
        _ => 0,
    }
}

pub fn scale_recipe_with_darcy_physics(
    orig_dose_g: f32,
    orig_water_ml: f32,
    orig_temp_c: i16,
    orig_grind_microns: i32,
    orig_duration_sec: i32,
    steps: &[ScalePourStepInput],
    target_dose_g: f32,
    flavor_bias: &str,
    grinder: Option<&GrinderCatalogDto>,
    user_zero_offset: f32,
) -> ScaledRecipeDto {
    let safe_orig_dose = orig_dose_g.max(5.0);
    let safe_target = target_dose_g.clamp(5.0, 250.0);
    let lambda = safe_target / safe_orig_dose;

    let scaled_water = (orig_water_ml * lambda).round();
    let scaled_microns = ((orig_grind_microns as f32) * lambda.powf(DARCY_BED_EXPONENT))
        .round()
        .clamp(150.0, 1800.0) as i32;
    let scaled_duration = ((orig_duration_sec as f32) * lambda.powf(DRAWDOWN_EXPONENT))
        .round()
        .clamp(15.0, 86400.0) as i32;
    let scaled_temp = (orig_temp_c + flavor_bias_temp_delta(flavor_bias)).clamp(4, 100);

    let time_ratio = scaled_duration as f32 / orig_duration_sec.max(15) as f32;
    let scaled_steps = steps
        .iter()
        .map(|s| ScalePourStepInput {
            step_num: s.step_num,
            title: s.title.clone(),
            start_sec: ((s.start_sec as f32) * time_ratio).round() as i32,
            end_sec: ((s.end_sec as f32) * time_ratio).round().max(1.0) as i32,
            pour_ml: (s.pour_ml * lambda).round(),
        })
        .collect();

    let translated_grind = grinder
        .map(|g| translate_microns_to_grinder_clicks(scaled_microns, g, user_zero_offset));

    ScaledRecipeDto {
        orig_dose_g: safe_orig_dose,
        target_dose_g: safe_target,
        scale_factor_lambda: lambda,
        scaled_water_ml: scaled_water,
        scaled_temp_c: scaled_temp,
        scaled_grind_microns: scaled_microns,
        scaled_duration_sec: scaled_duration,
        translated_grind,
        scaled_steps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_c40(red_clix: bool) -> GrinderCatalogDto {
        GrinderCatalogDto {
            grinder_code: if red_clix { "COMANDANTE_C40_REDCLIX" } else { "COMANDANTE_C40_STD" }.into(),
            brand_name: "Comandante".into(),
            model_name: if red_clix { "C40 MK4 (Red Clix)" } else { "C40 MK4 (Standard)" }.into(),
            burr_type: "Nitro Blade".into(),
            microns_per_click: if red_clix { 15.0 } else { 30.0 },
            zero_burr_offset_microns: 0.0,
            min_clicks: 8.0,
            max_clicks: 90.0,
            click_step: 1.0,
            display_unit: "Clicks".into(),
            is_popular: true,
        }
    }

    #[test]
    fn grinder_translates_660_microns_for_c40_std_and_redclix() {
        let std = translate_microns_to_grinder_clicks(660, &sample_c40(false), 0.0);
        assert_eq!(std.setting_value, 22.0);
        assert!(std.formatted_pill.contains("22 Clicks"));

        let red = translate_microns_to_grinder_clicks(660, &sample_c40(true), 0.0);
        assert_eq!(red.setting_value, 44.0);
        assert!(red.formatted_pill.contains("44 Clicks"));
    }

    #[test]
    fn darcy_scaler_scales_20g_to_15g_and_finer_microns() {
        let std = sample_c40(false);
        let scaled = scale_recipe_with_darcy_physics(
            20.0, 300.0, 93, 660, 180, &[], 15.0, "BALANCED", Some(&std), 0.0,
        );
        assert_eq!(scaled.scaled_water_ml, 225.0);
        assert!(scaled.scaled_grind_microns < 660);
        assert!(scaled.scaled_duration_sec < 180);
        assert_eq!(scaled.translated_grind.map(|t| t.setting_value), Some(21.0));
    }
}
