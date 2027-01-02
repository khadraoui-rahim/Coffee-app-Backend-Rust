//! Scalable PostgreSQL-backed NotificationService (runtime SQLx 0.8 queries).

use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;
use crate::notifications::models::{
    NotificationKind, NotificationListResponse, NotificationResponse,
};

pub fn clamp_pagination(page: Option<u32>, limit: Option<u32>) -> (u32, u32, i64) {
    let p = page.unwrap_or(1).max(1);
    let l = limit.unwrap_or(20).clamp(1, 100);
    let offset = ((p - 1) as i64) * (l as i64);
    (p, l, offset)
}

#[derive(Clone)]
pub struct NotificationService {
    pool: PgPool,
}

impl NotificationService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn notify_user(
        &self,
        user_id: i32,
        kind: NotificationKind,
        title: &str,
        body: &str,
        entity_type: Option<&str>,
        entity_id: Option<&str>,
    ) -> Result<NotificationResponse, ApiError> {
        let row = sqlx::query_as::<_, NotificationResponse>(
            r#"
            INSERT INTO notifications (user_id, kind, title, body, entity_type, entity_id)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, user_id, kind, title, body, entity_type, entity_id, is_read, created_at
            "#,
        )
        .bind(user_id)
        .bind(kind.as_str())
        .bind(title)
        .bind(body)
        .bind(entity_type)
        .bind(entity_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(row)
    }

    /// Broadcast a notification to all registered users in a single set-based INSERT.
    pub async fn broadcast_all(
        &self,
        kind: NotificationKind,
        title: &str,
        body: &str,
        entity_type: Option<&str>,
        entity_id: Option<&str>,
    ) -> Result<u64, ApiError> {
        let res = sqlx::query(
            r#"
            INSERT INTO notifications (user_id, kind, title, body, entity_type, entity_id)
            SELECT id, $1, $2, $3, $4, $5
            FROM users
            "#,
        )
        .bind(kind.as_str())
        .bind(title)
        .bind(body)
        .bind(entity_type)
        .bind(entity_id)
        .execute(&self.pool)
        .await?;

        Ok(res.rows_affected())
    }

    pub async fn unread_count(&self, user_id: i32) -> Result<i64, ApiError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::BIGINT FROM notifications WHERE user_id = $1 AND is_read = FALSE",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(count)
    }

    pub async fn list_for_user(
        &self,
        user_id: i32,
        unread_only: bool,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<NotificationListResponse, ApiError> {
        let (p, l, offset) = clamp_pagination(page, limit);
        let fetch_limit = (l as i64) + 1;

        let mut items = if unread_only {
            sqlx::query_as::<_, NotificationResponse>(
                r#"
                SELECT id, user_id, kind, title, body, entity_type, entity_id, is_read, created_at
                FROM notifications
                WHERE user_id = $1 AND is_read = FALSE
                ORDER BY created_at DESC
                LIMIT $2 OFFSET $3
                "#,
            )
            .bind(user_id)
            .bind(fetch_limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, NotificationResponse>(
                r#"
                SELECT id, user_id, kind, title, body, entity_type, entity_id, is_read, created_at
                FROM notifications
                WHERE user_id = $1
                ORDER BY created_at DESC
                LIMIT $2 OFFSET $3
                "#,
            )
            .bind(user_id)
            .bind(fetch_limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?
        };

        let has_more = items.len() > l as usize;
        if has_more {
            items.truncate(l as usize);
        }
        let unread_count = self.unread_count(user_id).await?;

        Ok(NotificationListResponse {
            items,
            unread_count,
            page: p,
            limit: l,
            has_more,
        })
    }

    pub async fn mark_read(&self, user_id: i32, id: Uuid) -> Result<bool, ApiError> {
        let res = sqlx::query(
            "UPDATE notifications SET is_read = TRUE WHERE id = $1 AND user_id = $2 AND is_read = FALSE",
        )
        .bind(id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn mark_all_read(&self, user_id: i32) -> Result<u64, ApiError> {
        let res = sqlx::query(
            "UPDATE notifications SET is_read = TRUE WHERE user_id = $1 AND is_read = FALSE",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn delete_notification(&self, user_id: i32, id: Uuid) -> Result<bool, ApiError> {
        let res = sqlx::query("DELETE FROM notifications WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_pagination_bounds() {
        assert_eq!(clamp_pagination(None, None), (1, 20, 0));
        assert_eq!(clamp_pagination(Some(0), Some(0)), (1, 1, 0));
        assert_eq!(clamp_pagination(Some(3), Some(25)), (3, 25, 50));
        assert_eq!(clamp_pagination(Some(2), Some(500)), (2, 100, 100));
    }
}
