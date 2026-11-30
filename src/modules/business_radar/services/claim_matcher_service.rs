use uuid::Uuid;

use crate::{
    core::AppState,
    modules::business_radar::{
        dto::{CheckNearbyClaimRequest, ClaimCandidateDto},
        error::BusinessRadarError,
        repositories::business_radar_repo,
    },
};

const CLAIM_SEARCH_RADIUS_METERS: f64 = 60.0;

pub fn jaro_winkler_similarity(a: &str, b: &str) -> f64 {
    let s1: Vec<char> = a.trim().to_lowercase().chars().collect();
    let s2: Vec<char> = b.trim().to_lowercase().chars().collect();
    if s1.is_empty() && s2.is_empty() {
        return 1.0;
    }
    if s1.is_empty() || s2.is_empty() {
        return 0.0;
    }
    let max_dist = (s1.len().max(s2.len()) / 2).saturating_sub(1);
    let mut m1 = vec![false; s1.len()];
    let mut m2 = vec![false; s2.len()];
    let mut matches = 0.0;

    for (i, &c1) in s1.iter().enumerate() {
        let start = i.saturating_sub(max_dist);
        let end = (i + max_dist + 1).min(s2.len());
        for j in start..end {
            if !m2[j] && c1 == s2[j] {
                m1[i] = true;
                m2[j] = true;
                matches += 1.0;
                break;
            }
        }
    }
    if matches == 0.0 {
        return 0.0;
    }
    let mut transpositions = 0.0;
    let mut k = 0usize;
    for (i, &matched) in m1.iter().enumerate() {
        if !matched {
            continue;
        }
        while !m2[k] {
            k += 1;
        }
        if s1[i] != s2[k] {
            transpositions += 1.0;
        }
        k += 1;
    }
    let m = matches;
    let jaro = (m / s1.len() as f64 + m / s2.len() as f64 + (m - transpositions / 2.0) / m) / 3.0;
    let prefix = s1.iter().zip(s2.iter()).take(4).take_while(|(x, y)| x == y).count() as f64;
    (jaro + prefix * 0.1 * (1.0 - jaro)).min(1.0)
}

pub async fn find_claim_candidates(
    state: &AppState,
    owner_user_id: Uuid,
    req: &CheckNearbyClaimRequest,
) -> Result<Vec<ClaimCandidateDto>, BusinessRadarError> {
    let near_ids = state.caches.beans_radar_rtree.find_nearby_claim_candidates(
        req.latitude,
        req.longitude,
        CLAIM_SEARCH_RADIUS_METERS,
    );
    if near_ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = near_ids.iter().map(|(id, _)| *id).collect();
    let rows = business_radar_repo::fetch_claim_candidates_by_ids(&state.pool, &ids).await?;

    let mut out = Vec::new();
    for row in rows {
        let dist_m = near_ids
            .iter()
            .find(|(id, _)| *id == row.id)
            .map(|(_, d)| (*d * 10.0).round() / 10.0)
            .unwrap_or(0.0);
        let sim = jaro_winkler_similarity(&req.name, &row.name);
        let taken = row.owner_business_user_id.is_some_and(|o| o != owner_user_id);
        out.push(ClaimCandidateDto {
            place_id: row.id,
            name: row.name,
            full_address: row.full_address,
            city_kabupaten: row.city_kabupaten,
            rating: row.rating,
            reviews_count: row.reviews_count,
            distance_meters: dist_m,
            name_similarity: (sim * 100.0).round() / 100.0,
            already_claimed_by_other: taken,
        });
    }
    out.sort_by(|a, b| a.distance_meters.total_cmp(&b.distance_meters));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaro_winkler_matches_similar_cafe_names() {
        assert!(jaro_winkler_similarity("Kopi Senja", "Kopi Senja Slow Bar") > 0.80);
        assert!(jaro_winkler_similarity("Tovi Coffee", "Tovi Coffee") > 0.99);
        assert!(jaro_winkler_similarity("Kopi A", "Bakso Solo") < 0.6);
    }
}
