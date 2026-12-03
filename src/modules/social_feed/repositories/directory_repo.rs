use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;

use crate::modules::social_feed::{
    cursor::DirectoryCursor, error::SocialFeedError, models::ProfileDirectoryRow,
};

pub fn normalize_search_query(raw: Option<&str>) -> String {
    let mut s = raw.unwrap_or("").trim().to_lowercase();
    loop {
        if let Some(rest) = s.strip_prefix('@').or_else(|| s.strip_prefix('#')) {
            s = rest.trim_start().to_string();
            continue;
        }
        if let Some(rest) = s
            .strip_prefix("id:")
            .or_else(|| s.strip_prefix("barista:"))
            .or_else(|| s.strip_prefix("uid:"))
        {
            s = rest.trim_start().to_string();
            continue;
        }
        break;
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn compact_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Mengekstrak potongan hex Barista ID bila query berbentuk `CFL-8F2A1C3D`, `ID-8F2A`, atau prefix UUID.
pub fn extract_barista_id_hex(clean_query: &str) -> Option<String> {
    let stripped = clean_query
        .strip_prefix("cfl-")
        .or_else(|| clean_query.strip_prefix("cfl "))
        .or_else(|| clean_query.strip_prefix("id-"))
        .or_else(|| clean_query.strip_prefix("id "))
        .unwrap_or(clean_query);
    let compact = compact_token(stripped);
    if compact.len() >= 4
        && compact.len() <= 32
        && compact.chars().all(|c| c.is_ascii_hexdigit())
    {
        Some(compact)
    } else {
        None
    }
}

fn bounded_levenshtein(a: &[char], b: &[char]) -> usize {
    let m = a.len();
    let n = b.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn similarity_ratio(a: &str, b: &str) -> f64 {
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let max_len = ca.len().max(cb.len());
    if max_len == 0 {
        return 1.0;
    }
    let dist = bounded_levenshtein(&ca, &cb);
    1.0 - (dist as f64 / max_len as f64)
}

/// Menghitung skor relevansi pencarian Barista berdasarkan username, nama lengkap, display name,
/// Barista ID (UUID / short ID `CFL-...`), multi-token, normalisasi pemisah, serta toleransi typo ringan.
pub fn score_directory_candidate(
    user_id: Uuid,
    username: &str,
    display_name: &str,
    full_name: &str,
    bio: &str,
    rank_title: &str,
    clean_query: &str,
) -> Option<i32> {
    if clean_query.is_empty() {
        return Some(100);
    }

    let u_low = username.trim().to_lowercase();
    let d_low = display_name.trim().to_lowercase();
    let f_low = full_name.trim().to_lowercase();
    let r_low = rank_title.trim().to_lowercase();
    let bio_low = bio.trim().to_lowercase();
    let id_low = user_id.to_string().to_lowercase();
    let id_compact = compact_token(&id_low);
    let compact_q = compact_token(clean_query);
    let id_hex_q = extract_barista_id_hex(clean_query);

    let mut best: i32 = 0;

    if let Some(ref hex_q) = id_hex_q {
        if id_compact == *hex_q || id_low == clean_query {
            best = best.max(1000);
        } else if id_compact.starts_with(hex_q) {
            best = best.max(960);
        } else if id_compact.contains(hex_q) {
            best = best.max(820);
        }
    }

    if u_low == clean_query || d_low == clean_query || f_low == clean_query {
        best = best.max(980);
    }
    if u_low.starts_with(clean_query) {
        best = best.max(920);
    }
    if d_low.starts_with(clean_query) || f_low.starts_with(clean_query) {
        best = best.max(900);
    }

    let u_cmp = compact_token(&u_low);
    let d_cmp = compact_token(&d_low);
    let f_cmp = compact_token(&f_low);
    if !compact_q.is_empty() {
        if u_cmp == compact_q || d_cmp == compact_q || f_cmp == compact_q {
            best = best.max(950);
        } else if u_cmp.starts_with(&compact_q)
            || d_cmp.starts_with(&compact_q)
            || f_cmp.starts_with(&compact_q)
        {
            best = best.max(870);
        } else if u_cmp.contains(&compact_q)
            || d_cmp.contains(&compact_q)
            || f_cmp.contains(&compact_q)
        {
            best = best.max(760);
        }
    }

    if u_low.contains(clean_query) || d_low.contains(clean_query) || f_low.contains(clean_query) {
        best = best.max(790);
    } else if r_low.contains(clean_query) || bio_low.contains(clean_query) {
        best = best.max(540);
    }

    let tokens: Vec<&str> = clean_query.split_whitespace().collect();
    if tokens.len() > 1 {
        let combined = format!("{u_low} {d_low} {f_low} {r_low} {bio_low} {id_low} {id_compact}");
        let all_match = tokens.iter().all(|tok| {
            let cmp = compact_token(tok);
            combined.contains(tok)
                || (!cmp.is_empty()
                    && (u_cmp.contains(&cmp)
                        || d_cmp.contains(&cmp)
                        || f_cmp.contains(&cmp)
                        || id_compact.contains(&cmp)))
        });
        if all_match {
            best = best.max(840);
        }
    }

    if best == 0 && compact_q.len() >= 3 {
        let words: Vec<String> = format!("{u_low} {d_low} {f_low}")
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_string())
            .collect();
        for w in &words {
            let sim = similarity_ratio(&compact_q, w);
            if sim >= 0.68 {
                best = best.max((sim * 700.0).round() as i32);
            } else if w.starts_with(&compact_q) {
                best = best.max(740);
            }
        }
        if words.len() > 1 {
            let sim_full = similarity_ratio(&compact_q, &d_cmp).max(similarity_ratio(&compact_q, &f_cmp));
            if sim_full >= 0.66 {
                best = best.max((sim_full * 690.0).round() as i32);
            }
        }
    }

    if best > 0 { Some(best) } else { None }
}

#[derive(Debug, sqlx::FromRow)]
struct CandidateProfileRow {
    user_id: Uuid,
    username: String,
    display_name: String,
    full_name: String,
    bio: String,
    avatar_url: Option<String>,
    account_tier: String,
    total_xp: i64,
    barista_level: i32,
    barista_rank_title: String,
    followers_count: i32,
    total_threads_count: i32,
    recent_brew_snapshot: Option<serde_json::Value>,
}

impl From<CandidateProfileRow> for ProfileDirectoryRow {
    fn from(r: CandidateProfileRow) -> Self {
        Self {
            user_id: r.user_id,
            username: r.username,
            display_name: r.display_name,
            bio: r.bio,
            avatar_url: r.avatar_url,
            account_tier: r.account_tier,
            total_xp: r.total_xp,
            barista_level: r.barista_level,
            barista_rank_title: r.barista_rank_title,
            followers_count: r.followers_count,
            total_threads_count: r.total_threads_count,
            recent_brew_snapshot: r.recent_brew_snapshot,
        }
    }
}

pub async fn search_directory_profiles(
    pool: &PgPool,
    search: Option<&str>,
    cursor: Option<DirectoryCursor>,
    limit: i64,
) -> Result<Vec<ProfileDirectoryRow>, SocialFeedError> {
    let clean = normalize_search_query(search);
    let compact = compact_token(&clean);
    let contains_pattern = format!("%{clean}%");
    let compact_pattern = if compact.is_empty() {
        contains_pattern.clone()
    } else {
        format!("%{compact}%")
    };
    let id_hex_pattern = extract_barista_id_hex(&clean)
        .map(|h| format!("%{h}%"))
        .unwrap_or_else(|| compact_pattern.clone());
    let first_token_pattern = clean
        .split_whitespace()
        .next()
        .map(|t| format!("%{t}%"))
        .unwrap_or_else(|| contains_pattern.clone());

    if clean.is_empty() {
        let rows = match cursor {
            Some(c) => {
                sqlx::query_as::<_, ProfileDirectoryRow>(
                    r#"SELECT u.id AS user_id,
                              COALESCE(NULLIF(p.username, ''), LEFT(u.username, 40)) AS username,
                              COALESCE(NULLIF(p.display_name, ''), NULLIF(u.full_name, ''), u.username) AS display_name,
                              COALESCE(NULLIF(p.bio, ''), NULLIF(u.bio, ''), 'Barista & V60 Enthusiast di Coffee Labs') AS bio,
                              COALESCE(p.avatar_url, u.avatar_url) AS avatar_url,
                              COALESCE(NULLIF(p.account_tier, ''), INITCAP(COALESCE(u.tier, 'trial'))) AS account_tier,
                              COALESCE(p.total_xp, 0)::bigint AS total_xp,
                              COALESCE(p.barista_level, 1)::int AS barista_level,
                              COALESCE(NULLIF(p.barista_rank_title, ''), 'Home Brewer') AS barista_rank_title,
                              COALESCE(p.followers_count, 0)::int AS followers_count,
                              COALESCE(p.total_threads_count, 0)::int AS total_threads_count,
                              p.recent_brew_snapshot
                       FROM users u
                       LEFT JOIN user_profile_projections p ON p.user_id = u.id
                       WHERE LOWER(COALESCE(u.status, 'approved')) NOT IN ('declined', 'banned', 'suspended', 'deleted', 'rejected')
                         AND (COALESCE(p.total_xp, 0) < $1 OR (COALESCE(p.total_xp, 0) = $1 AND u.id < $2))
                       ORDER BY COALESCE(p.total_xp, 0) DESC, u.id DESC
                       LIMIT $3"#,
                )
                .bind(c.total_xp)
                .bind(c.user_id)
                .bind(limit)
                .fetch_all(pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, ProfileDirectoryRow>(
                    r#"SELECT u.id AS user_id,
                              COALESCE(NULLIF(p.username, ''), LEFT(u.username, 40)) AS username,
                              COALESCE(NULLIF(p.display_name, ''), NULLIF(u.full_name, ''), u.username) AS display_name,
                              COALESCE(NULLIF(p.bio, ''), NULLIF(u.bio, ''), 'Barista & V60 Enthusiast di Coffee Labs') AS bio,
                              COALESCE(p.avatar_url, u.avatar_url) AS avatar_url,
                              COALESCE(NULLIF(p.account_tier, ''), INITCAP(COALESCE(u.tier, 'trial'))) AS account_tier,
                              COALESCE(p.total_xp, 0)::bigint AS total_xp,
                              COALESCE(p.barista_level, 1)::int AS barista_level,
                              COALESCE(NULLIF(p.barista_rank_title, ''), 'Home Brewer') AS barista_rank_title,
                              COALESCE(p.followers_count, 0)::int AS followers_count,
                              COALESCE(p.total_threads_count, 0)::int AS total_threads_count,
                              p.recent_brew_snapshot
                       FROM users u
                       LEFT JOIN user_profile_projections p ON p.user_id = u.id
                       WHERE LOWER(COALESCE(u.status, 'approved')) NOT IN ('declined', 'banned', 'suspended', 'deleted', 'rejected')
                       ORDER BY COALESCE(p.total_xp, 0) DESC, u.updated_at DESC, u.id DESC
                       LIMIT $1"#,
                )
                .bind(limit)
                .fetch_all(pool)
                .await?
            }
        };
        return Ok(rows);
    }

    // Search non-empty: gabungkan SQL multi-sinyal (`users` + `user_profile_projections` + UUID/ID)
    // lalu jalankan scoring & fallback fuzzy bila kandidat masih di bawah limit.
    let candidate_limit = (limit * 4).clamp(60, 200);
    let mut candidates = sqlx::query_as::<_, CandidateProfileRow>(
        r#"SELECT u.id AS user_id,
                  COALESCE(NULLIF(p.username, ''), LEFT(u.username, 40)) AS username,
                  COALESCE(NULLIF(p.display_name, ''), NULLIF(u.full_name, ''), u.username) AS display_name,
                  COALESCE(u.full_name, '') AS full_name,
                  COALESCE(NULLIF(p.bio, ''), NULLIF(u.bio, ''), 'Barista & V60 Enthusiast di Coffee Labs') AS bio,
                  COALESCE(p.avatar_url, u.avatar_url) AS avatar_url,
                  COALESCE(NULLIF(p.account_tier, ''), INITCAP(COALESCE(u.tier, 'trial'))) AS account_tier,
                  COALESCE(p.total_xp, 0)::bigint AS total_xp,
                  COALESCE(p.barista_level, 1)::int AS barista_level,
                  COALESCE(NULLIF(p.barista_rank_title, ''), 'Home Brewer') AS barista_rank_title,
                  COALESCE(p.followers_count, 0)::int AS followers_count,
                  COALESCE(p.total_threads_count, 0)::int AS total_threads_count,
                  p.recent_brew_snapshot
           FROM users u
           LEFT JOIN user_profile_projections p ON p.user_id = u.id
           WHERE LOWER(COALESCE(u.status, 'approved')) NOT IN ('declined', 'banned', 'suspended', 'deleted', 'rejected')
             AND (
                 LOWER(u.username) LIKE $1
                 OR LOWER(COALESCE(p.username, '')) LIKE $1
                 OR LOWER(COALESCE(u.full_name, '')) LIKE $1
                 OR LOWER(COALESCE(p.display_name, '')) LIKE $1
                 OR LOWER(COALESCE(p.barista_rank_title, '')) LIKE $1
                 OR LOWER(COALESCE(p.bio, '')) LIKE $1
                 OR LOWER(u.id::text) LIKE $1
                 OR LOWER(REPLACE(u.id::text, '-', '')) LIKE $3
                 OR REGEXP_REPLACE(LOWER(COALESCE(u.username, '') || ' ' || COALESCE(u.full_name, '') || ' ' || COALESCE(p.display_name, '')), '[\s_.-]+', '', 'g') LIKE $2
                 OR LOWER(COALESCE(u.username, '') || ' ' || COALESCE(u.full_name, '') || ' ' || COALESCE(p.display_name, '')) LIKE $4
             )
           ORDER BY COALESCE(p.total_xp, 0) DESC, u.updated_at DESC
           LIMIT $5"#,
    )
    .bind(&contains_pattern)
    .bind(&compact_pattern)
    .bind(&id_hex_pattern)
    .bind(&first_token_pattern)
    .bind(candidate_limit)
    .fetch_all(pool)
    .await?;

    if (candidates.len() as i64) < limit && compact.len() >= 3 {
        let seen_ids: HashSet<Uuid> = candidates.iter().map(|c| c.user_id).collect();
        let broad_pool = sqlx::query_as::<_, CandidateProfileRow>(
            r#"SELECT u.id AS user_id,
                      COALESCE(NULLIF(p.username, ''), LEFT(u.username, 40)) AS username,
                      COALESCE(NULLIF(p.display_name, ''), NULLIF(u.full_name, ''), u.username) AS display_name,
                      COALESCE(u.full_name, '') AS full_name,
                      COALESCE(NULLIF(p.bio, ''), NULLIF(u.bio, ''), 'Barista & V60 Enthusiast di Coffee Labs') AS bio,
                      COALESCE(p.avatar_url, u.avatar_url) AS avatar_url,
                      COALESCE(NULLIF(p.account_tier, ''), INITCAP(COALESCE(u.tier, 'trial'))) AS account_tier,
                      COALESCE(p.total_xp, 0)::bigint AS total_xp,
                      COALESCE(p.barista_level, 1)::int AS barista_level,
                      COALESCE(NULLIF(p.barista_rank_title, ''), 'Home Brewer') AS barista_rank_title,
                      COALESCE(p.followers_count, 0)::int AS followers_count,
                      COALESCE(p.total_threads_count, 0)::int AS total_threads_count,
                      p.recent_brew_snapshot
               FROM users u
               LEFT JOIN user_profile_projections p ON p.user_id = u.id
               WHERE LOWER(COALESCE(u.status, 'approved')) NOT IN ('declined', 'banned', 'suspended', 'deleted', 'rejected')
               ORDER BY COALESCE(p.total_xp, 0) DESC, u.updated_at DESC
               LIMIT 250"#,
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        for row in broad_pool {
            if !seen_ids.contains(&row.user_id) {
                candidates.push(row);
            }
        }
    }

    let mut scored: Vec<(i32, CandidateProfileRow)> = candidates
        .into_iter()
        .filter_map(|row| {
            score_directory_candidate(
                row.user_id,
                &row.username,
                &row.display_name,
                &row.full_name,
                &row.bio,
                &row.barista_rank_title,
                &clean,
            )
            .map(|score| (score, row))
        })
        .collect();

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.total_xp.cmp(&a.1.total_xp))
            .then_with(|| b.1.user_id.cmp(&a.1.user_id))
    });

    if let Some(c) = cursor {
        scored.retain(|(_, r)| r.total_xp < c.total_xp || (r.total_xp == c.total_xp && r.user_id < c.user_id));
    }

    Ok(scored
        .into_iter()
        .take(limit as usize)
        .map(|(_, row)| row.into())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_prefixes_and_whitespace() {
        assert_eq!(normalize_search_query(Some("  @Rusdi  Fn ")), "rusdi fn");
        assert_eq!(normalize_search_query(Some("ID: 8f2a1c3d")), "8f2a1c3d");
        assert_eq!(normalize_search_query(Some("barista: risa")), "risa");
    }

    #[test]
    fn matches_name_compact_multi_token_fuzzy_and_barista_id() {
        let rusdi_id = Uuid::parse_str("8f2a1c3d-4411-4abc-9900-112233445566").unwrap();
        let risa_id = Uuid::parse_str("a1b2c3d4-9988-4def-8811-665544332211").unwrap();

        // Compact separator mismatch (`rusdi fn` -> `rusdifn08`)
        assert!(score_directory_candidate(
            rusdi_id,
            "rusdifn08",
            "Rusdi Brew",
            "Rusdi Fathan",
            "Slow Bar",
            "Sensory Alchemist",
            "rusdi fn"
        ).is_some());

        // Full name search when display_name lags behind (`risa` -> full_name `Risa Putri`)
        assert!(score_directory_candidate(
            risa_id,
            "barista_02",
            "Barista 02",
            "Risa Putri",
            "Manual brew enthusiast",
            "Home Brewer",
            "risa"
        ).is_some());

        // Typo tolerance (`risha` -> `Risa`)
        assert!(score_directory_candidate(
            risa_id,
            "risa_v60",
            "Risa V60",
            "Risa Putri",
            "",
            "Home Brewer",
            "risha"
        ).is_some());

        // Barista short ID lookup (`CFL-8F2A1C3D` or `8f2a1c3d`)
        let id_score = score_directory_candidate(
            rusdi_id,
            "rusdifn08",
            "Rusdi",
            "Rusdi",
            "",
            "Home Brewer",
            "cfl-8f2a1c3d",
        );
        assert!(id_score.unwrap_or(0) >= 900);
    }
}
