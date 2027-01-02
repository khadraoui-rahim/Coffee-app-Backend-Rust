use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    OrderStatus,
    OrderPayment,
    Promo,
    Review,
    System,
}

impl NotificationKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationKind::OrderStatus => "order_status",
            NotificationKind::OrderPayment => "order_payment",
            NotificationKind::Promo => "promo",
            NotificationKind::Review => "review",
            NotificationKind::System => "system",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct NotificationResponse {
    pub id: Uuid,
    pub user_id: i32,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub is_read: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NotificationQuery {
    pub unread_only: Option<bool>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct NotificationListResponse {
    pub items: Vec<NotificationResponse>,
    pub unread_count: i64,
    pub page: u32,
    pub limit: u32,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UnreadCountResponse {
    pub unread_count: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateNotificationRequest {
    /// Target user ID. If omitted, broadcasts to all users.
    pub user_id: Option<i32>,
    pub kind: NotificationKind,
    pub title: String,
    pub body: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_kind_as_str() {
        assert_eq!(NotificationKind::OrderStatus.as_str(), "order_status");
        assert_eq!(NotificationKind::OrderPayment.as_str(), "order_payment");
        assert_eq!(NotificationKind::Promo.as_str(), "promo");
        assert_eq!(NotificationKind::Review.as_str(), "review");
        assert_eq!(NotificationKind::System.as_str(), "system");
    }

    #[test]
    fn test_notification_kind_serde_roundtrip() {
        let json = serde_json::to_string(&NotificationKind::OrderStatus).unwrap();
        assert_eq!(json, "\"order_status\"");
        let parsed: NotificationKind = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, NotificationKind::OrderStatus);
    }
}
