use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::chat::{
    error::ChatError,
    models::{ChatPeerRow, ParticipantWatermarkRow},
};

pub async fn get_participant_ids(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<Vec<Uuid>, ChatError> {
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM conversation_participants WHERE conversation_id = $1",
    )
    .bind(conversation_id)
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

pub async fn get_peer_contact_ids(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Uuid>, ChatError> {
    let ids = sqlx::query_scalar::<_, Uuid>(
        r#"SELECT DISTINCT cp2.user_id
           FROM conversation_participants cp1
           INNER JOIN conversation_participants cp2
               ON cp1.conversation_id = cp2.conversation_id
           WHERE cp1.user_id = $1 AND cp2.user_id <> $1
           LIMIT 200"#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

pub async fn advance_watermark(
    pool: &PgPool,
    conversation_id: Uuid,
    user_id: Uuid,
    up_to_seq_id: i64,
    is_read: bool,
) -> Result<ParticipantWatermarkRow, ChatError> {
    let read_target = if is_read { up_to_seq_id } else { 0 };
    let row = sqlx::query_as::<_, ParticipantWatermarkRow>(
        r#"UPDATE conversation_participants
           SET last_delivered_seq_id = GREATEST(last_delivered_seq_id, $3),
               last_read_seq_id = GREATEST(last_read_seq_id, $4)
           WHERE conversation_id = $1 AND user_id = $2
           RETURNING conversation_id, user_id, last_delivered_seq_id, last_read_seq_id"#,
    )
    .bind(conversation_id)
    .bind(user_id)
    .bind(up_to_seq_id)
    .bind(read_target)
    .fetch_optional(pool)
    .await?
    .ok_or(ChatError::NotParticipant)?;

    Ok(row)
}

pub async fn search_peers(
    pool: &PgPool,
    exclude_user_id: Uuid,
    query: Option<&str>,
    limit: i64,
) -> Result<Vec<ChatPeerRow>, ChatError> {
    let clean = crate::modules::social_feed::repositories::directory_repo::normalize_search_query(query);
    let compact = crate::modules::social_feed::repositories::directory_repo::compact_token(&clean);
    let pattern = format!("%{clean}%");
    let compact_pattern = if compact.is_empty() {
        pattern.clone()
    } else {
        format!("%{compact}%")
    };
    let id_hex_pattern = crate::modules::social_feed::repositories::directory_repo::extract_barista_id_hex(&clean)
        .map(|h| format!("%{h}%"))
        .unwrap_or_else(|| compact_pattern.clone());
    let prefix_pattern = format!("{clean}%");

    let rows = sqlx::query_as::<_, ChatPeerRow>(
        r#"SELECT id, username, full_name, avatar_url, role
           FROM users
           WHERE id <> $1
             AND LOWER(COALESCE(status, 'approved')) NOT IN ('declined', 'banned', 'suspended', 'deleted', 'rejected')
             AND (
                 $2 = '%%'
                 OR username ILIKE $2
                 OR full_name ILIKE $2
                 OR id::text ILIKE $2
                 OR LOWER(REPLACE(id::text, '-', '')) LIKE $4
                 OR REGEXP_REPLACE(LOWER(COALESCE(username, '') || ' ' || COALESCE(full_name, '')), '[\s_.-]+', '', 'g') LIKE $3
             )
           ORDER BY
             CASE
               WHEN $5 = '' THEN 0
               WHEN LOWER(username) = $5 OR LOWER(full_name) = $5 THEN 0
               WHEN LOWER(username) LIKE $6 OR LOWER(full_name) LIKE $6 THEN 1
               WHEN LOWER(REPLACE(id::text, '-', '')) LIKE $4 THEN 2
               ELSE 3
             END ASC,
             updated_at DESC
           LIMIT $7"#,
    )
    .bind(exclude_user_id)
    .bind(&pattern)
    .bind(&compact_pattern)
    .bind(&id_hex_pattern)
    .bind(&clean)
    .bind(&prefix_pattern)
    .bind(limit.clamp(1, 50))
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
