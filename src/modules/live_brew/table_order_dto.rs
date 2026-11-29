use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use validator::Validate;

use crate::modules::live_brew::mirror_dto::{BusinessBrandingDto, CafeSeatDto};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderItemStationKind {
    KitchenFood,
    PastryBakery,
    BarDrink,
    ManualBrewLive,
}

impl OrderItemStationKind {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::KitchenFood => "KITCHEN_FOOD",
            Self::PastryBakery => "PASTRY_BAKERY",
            Self::BarDrink => "BAR_DRINK",
            Self::ManualBrewLive => "MANUAL_BREW_LIVE",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "KITCHEN_FOOD" => Self::KitchenFood,
            "PASTRY_BAKERY" => Self::PastryBakery,
            "MANUAL_BREW_LIVE" => Self::ManualBrewLive,
            _ => Self::BarDrink,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TableOrderItemStatus {
    Queued,
    Cooking,
    Preparing,
    BrewingLive,
    Plating,
    ReadyToServe,
    Served,
    Cancelled,
}

impl TableOrderItemStatus {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Queued => "QUEUED",
            Self::Cooking => "COOKING",
            Self::Preparing => "PREPARING",
            Self::BrewingLive => "BREWING_LIVE",
            Self::Plating => "PLATING",
            Self::ReadyToServe => "READY_TO_SERVE",
            Self::Served => "SERVED",
            Self::Cancelled => "CANCELLED",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "COOKING" => Self::Cooking,
            "PREPARING" => Self::Preparing,
            "BREWING_LIVE" => Self::BrewingLive,
            "PLATING" => Self::Plating,
            "READY_TO_SERVE" => Self::ReadyToServe,
            "SERVED" => Self::Served,
            "CANCELLED" => Self::Cancelled,
            _ => Self::Queued,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Queued => "Dalam Antrean",
            Self::Cooking => "Sedang Dimasak",
            Self::Preparing => "Sedang Dibuatkan",
            Self::BrewingLive => "Sedang Diseduh Live",
            Self::Plating => "Sedang Disajikan",
            Self::ReadyToServe => "Siap Diantar",
            Self::Served => "Sudah Diterima",
            Self::Cancelled => "Dibatalkan",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TableOrderOverallStatus {
    Active,
    AllServed,
    ClosedCleared,
}

impl TableOrderOverallStatus {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ALL_SERVED" => Self::AllServed,
            "CLOSED_CLEARED" => Self::ClosedCleared,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableOrderItemDto {
    pub id: Uuid,
    pub order_id: Uuid,
    pub seat_id: Uuid,
    pub station_kind: OrderItemStationKind,
    pub item_name: String,
    pub quantity: i16,
    pub variant_notes: Option<String>,
    pub status: TableOrderItemStatus,
    pub status_label_id: String,
    pub estimated_minutes: i16,
    pub status_started_server_ms: i64,
    pub eta_target_server_ms: Option<i64>,
    pub ready_server_ms: Option<i64>,
    pub served_server_ms: Option<i64>,
    pub linked_live_brew_session_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableLiveOrderDto {
    pub id: Uuid,
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub seat_label: Option<String>,
    pub zone_area: Option<String>,
    pub order_number: String,
    pub customer_name: String,
    pub customer_notes: Option<String>,
    pub overall_status: TableOrderOverallStatus,
    pub aggregate_version: i64,
    pub items: Vec<TableOrderItemDto>,
    pub created_server_ms: i64,
    pub updated_server_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessWorkspaceDto {
    pub branding: BusinessBrandingDto,
    pub seats: Vec<CafeSeatDto>,
    pub active_orders: Vec<TableLiveOrderDto>,
    pub server_epoch_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct AddTableOrderItemInput {
    pub station_kind: OrderItemStationKind,
    #[validate(length(min = 1, max = 140))]
    pub item_name: String,
    pub quantity: Option<i16>,
    pub variant_notes: Option<String>,
    pub estimated_minutes: Option<i16>,
    pub initial_status: Option<TableOrderItemStatus>,
}

#[derive(Debug, Clone, Deserialize, Validate)]
pub struct AddTableOrderRequest {
    pub customer_name: Option<String>,
    pub customer_notes: Option<String>,
    #[validate(length(min = 1, max = 30), nested)]
    pub items: Vec<AddTableOrderItemInput>,
}

#[derive(Debug, Clone, Deserialize, Validate)]
pub struct UpdateOrderItemRequest {
    pub status: Option<TableOrderItemStatus>,
    pub estimated_minutes: Option<i16>,
    pub delta_minutes: Option<i16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartItemLiveBrewRequest {
    pub method_id: Option<String>,
    pub method_name: Option<String>,
    pub recipe_title: Option<String>,
    pub recipe_snapshot_json: Option<Value>,
    pub bean_snapshot_json: Option<Value>,
}
