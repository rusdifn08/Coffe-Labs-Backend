use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum AccountTier {
    Trial = 0,
    Pro = 1,
    Business = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Capability {
    CustomSocialIdentity = 1 << 0,
    PublishWorldRecipe = 1 << 1,
    ProBaristaLabSettings = 1 << 2,
    PosKiosk = 1 << 3,
    SellerStore = 1 << 4,
    RadarPriority = 1 << 5,
    WaiterCall = 1 << 6,
    RoasteryStudio = 1 << 7,
}

impl AccountTier {
    pub fn from_str_lossy(raw: &str, role: &str) -> Self {
        if role.trim().eq_ignore_ascii_case("admin")
            || role.trim().eq_ignore_ascii_case("superadmin")
        {
            return Self::Business;
        }
        match raw.trim().to_ascii_lowercase().as_str() {
            "business" | "enterprise" | "admin" => Self::Business,
            "pro" => Self::Pro,
            _ => Self::Trial,
        }
    }

    pub fn has_capability(self, cap: Capability) -> bool {
        match cap {
            Capability::CustomSocialIdentity
            | Capability::PublishWorldRecipe
            | Capability::ProBaristaLabSettings => self >= Self::Pro,
            Capability::PosKiosk
            | Capability::SellerStore
            | Capability::RadarPriority
            | Capability::WaiterCall
            | Capability::RoasteryStudio => self == Self::Business,
        }
    }

    pub fn as_display_str(self) -> &'static str {
        match self {
            Self::Trial => "Trial",
            Self::Pro => "Pro",
            Self::Business => "Business",
        }
    }
}

/// Resolves effective tier with Graceful Expiry Masking:
/// expired subscriptions resolve cleanly to Trial view without mutating stored customizations.
pub fn resolve_effective_tier(
    raw_tier: &str,
    role: &str,
    subscription_expires_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> AccountTier {
    let parsed = AccountTier::from_str_lossy(raw_tier, role);
    if parsed == AccountTier::Trial {
        return AccountTier::Trial;
    }
    if role.trim().eq_ignore_ascii_case("admin") || role.trim().eq_ignore_ascii_case("superadmin") {
        return AccountTier::Business;
    }
    match subscription_expires_at {
        Some(exp) if exp <= now => AccountTier::Trial,
        _ => parsed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn assertion_1_business_inherits_pro_and_pro_denied_business_only() {
        let pro = AccountTier::Pro;
        let biz = AccountTier::Business;
        assert!(pro.has_capability(Capability::CustomSocialIdentity));
        assert!(pro.has_capability(Capability::PublishWorldRecipe));
        assert!(pro.has_capability(Capability::ProBaristaLabSettings));
        assert!(!pro.has_capability(Capability::PosKiosk));
        assert!(!pro.has_capability(Capability::SellerStore));
        assert!(!pro.has_capability(Capability::RadarPriority));
        assert!(!pro.has_capability(Capability::WaiterCall));

        assert!(biz.has_capability(Capability::CustomSocialIdentity));
        assert!(biz.has_capability(Capability::PublishWorldRecipe));
        assert!(biz.has_capability(Capability::ProBaristaLabSettings));
        assert!(biz.has_capability(Capability::PosKiosk));
        assert!(biz.has_capability(Capability::SellerStore));
        assert!(biz.has_capability(Capability::RadarPriority));
        assert!(biz.has_capability(Capability::WaiterCall));
    }

    #[test]
    fn assertion_2_expired_subscription_masks_to_trial_gracefully() {
        let now = Utc::now();
        let expired = Some(now - Duration::hours(2));
        let active = Some(now + Duration::days(30));

        assert_eq!(resolve_effective_tier("Pro", "user", expired, now), AccountTier::Trial);
        assert_eq!(resolve_effective_tier("Business", "user", expired, now), AccountTier::Trial);
        assert_eq!(resolve_effective_tier("Pro", "user", active, now), AccountTier::Pro);
        assert_eq!(resolve_effective_tier("Business", "user", active, now), AccountTier::Business);
        assert_eq!(resolve_effective_tier("Trial", "admin", expired, now), AccountTier::Business);
    }
}
