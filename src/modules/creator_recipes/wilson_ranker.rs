pub fn compute_wilson_promotion_score(
    avg_stars: f32,
    ratings_count: i32,
    verified_brews_count: i64,
    creator_brew_verified: bool,
) -> f64 {
    let n = ratings_count.max(0) as f64;
    let wilson = if n <= 0.0 {
        0.5
    } else {
        let z = 1.96f64;
        let z2 = z * z;
        let p_hat = ((avg_stars.clamp(1.0, 5.0) as f64) - 1.0) / 4.0;
        let num = p_hat + z2 / (2.0 * n)
            - z * ((p_hat * (1.0 - p_hat) + z2 / (4.0 * n)) / n).sqrt();
        (num / (1.0 + z2 / n)).max(0.0)
    };
    let volume_boost = (10.0 + (verified_brews_count.max(0) as f64)).log10();
    let tested_bonus = if creator_brew_verified { 1.15 } else { 1.0 };
    wilson * volume_boost * tested_bonus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_promotes_highly_brewed_and_tested_recipes() {
        let new_unrated = compute_wilson_promotion_score(0.0, 0, 0, false);
        let proven = compute_wilson_promotion_score(4.8, 40, 250, true);
        assert!(new_unrated.is_finite() && new_unrated >= 0.0);
        assert!(proven > new_unrated);
    }
}
