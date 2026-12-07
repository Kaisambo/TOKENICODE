use axum::http::HeaderMap;

/// Account-quota snapshot parsed from the `x-codex-*` response headers the
/// upstream Codex endpoint returns on every response. All fields optional so a
/// missing or malformed header degrades to `None` rather than failing.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitInfo {
    pub plan_type: Option<String>,
    pub active_limit: Option<String>,
    pub primary_used_percent: Option<f32>,
    pub primary_reset_at: Option<i64>,
    pub primary_reset_after_seconds: Option<u64>,
    pub primary_window_minutes: Option<u64>,
    pub secondary_used_percent: Option<f32>,
    pub secondary_reset_at: Option<i64>,
    pub secondary_window_minutes: Option<u64>,
    pub credits_has_credits: Option<bool>,
    pub credits_balance: Option<f64>,
    pub credits_unlimited: Option<bool>,
}

fn text(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn value<T: std::str::FromStr>(headers: &HeaderMap, name: &str) -> Option<T> {
    headers.get(name)?.to_str().ok()?.trim().parse::<T>().ok()
}

/// Parse `x-codex-*` headers. Returns `None` when the response carries no such
/// headers at all (e.g. a non-Codex upstream) so the UI keeps its last value.
pub fn parse(headers: &HeaderMap) -> Option<LimitInfo> {
    if !headers.iter().any(|(k, _)| k.as_str().starts_with("x-codex")) {
        return None;
    }
    Some(LimitInfo {
        plan_type: text(headers, "x-codex-plan-type"),
        active_limit: text(headers, "x-codex-active-limit"),
        primary_used_percent: value(headers, "x-codex-primary-used-percent"),
        primary_reset_at: value(headers, "x-codex-primary-reset-at"),
        primary_reset_after_seconds: value(headers, "x-codex-primary-reset-after-seconds"),
        primary_window_minutes: value(headers, "x-codex-primary-window-minutes"),
        secondary_used_percent: value(headers, "x-codex-secondary-used-percent"),
        secondary_reset_at: value(headers, "x-codex-secondary-reset-at"),
        secondary_window_minutes: value(headers, "x-codex-secondary-window-minutes"),
        credits_has_credits: value(headers, "x-codex-credits-has-credits"),
        credits_balance: value(headers, "x-codex-credits-balance"),
        credits_unlimited: value(headers, "x-codex-credits-unlimited"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderName, HeaderValue};

    fn map(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            m.insert(HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v).unwrap());
        }
        m
    }

    #[test]
    fn parses_full_header_set() {
        let m = map(&[
            ("x-codex-plan-type", "prolite"),
            ("x-codex-active-limit", "premium"),
            ("x-codex-primary-used-percent", "56"),
            ("x-codex-primary-reset-at", "1733500000"),
            ("x-codex-primary-reset-after-seconds", "7200"),
            ("x-codex-credits-has-credits", "true"),
            ("x-codex-credits-balance", "12.50"),
            ("x-codex-primary-window-minutes", "240"),
            ("x-codex-secondary-used-percent", "30"),
            ("x-codex-secondary-reset-at", "1733500000"),
            ("x-codex-secondary-window-minutes", "1440"),
            ("x-codex-credits-unlimited", "false"),
        ]);
        let info = parse(&m).unwrap();
        assert_eq!(info.plan_type.as_deref(), Some("prolite"));
        assert_eq!(info.active_limit.as_deref(), Some("premium"));
        assert_eq!(info.primary_used_percent, Some(56.0));
        assert_eq!(info.primary_reset_at, Some(1733500000));
        assert_eq!(info.primary_reset_after_seconds, Some(7200));
        assert_eq!(info.credits_has_credits, Some(true));
        assert_eq!(info.credits_balance, Some(12.5));
        assert_eq!(info.primary_window_minutes, Some(240));
        assert_eq!(info.secondary_used_percent, Some(30.0));
        assert_eq!(info.secondary_reset_at, Some(1733500000));
        assert_eq!(info.secondary_window_minutes, Some(1440));
        assert_eq!(info.credits_unlimited, Some(false));
    }

    #[test]
    fn returns_none_without_codex_headers() {
        let m = map(&[("content-type", "text/event-stream")]);
        assert!(parse(&m).is_none());
    }

    #[test]
    fn malformed_values_are_none_not_errors() {
        let m = map(&[("x-codex-primary-used-percent", "not-a-number")]);
        let info = parse(&m).unwrap();
        assert_eq!(info.primary_used_percent, None);
    }

    #[test]
    fn roundtrips_through_json() {
        let m = map(&[
            ("x-codex-plan-type", "prolite"),
            ("x-codex-primary-used-percent", "56"),
            ("x-codex-primary-reset-at", "1733500000"),
        ]);
        let info = parse(&m).unwrap();
        let json = serde_json::to_string(&info).unwrap();
        let back: LimitInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(back.plan_type.as_deref(), Some("prolite"));
        assert_eq!(back.primary_used_percent, Some(56.0));
        assert_eq!(back.primary_reset_at, Some(1733500000));
    }

    #[test]
    fn serializes_camel_case_wire_contract() {
        let m = map(&[
            ("x-codex-primary-used-percent", "56"),
            ("x-codex-primary-reset-after-seconds", "7200"),
        ]);
        let info = parse(&m).unwrap();
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"primaryUsedPercent\":56.0"), "{json}");
        assert!(json.contains("\"primaryResetAfterSeconds\":7200"), "{json}");
        assert!(!json.contains("primary_used_percent"), "{json}");
    }

    #[test]
    fn malformed_bool_is_none() {
        let m = map(&[("x-codex-credits-has-credits", "yes")]);
        let info = parse(&m).unwrap();
        assert_eq!(info.credits_has_credits, None);
    }
}
