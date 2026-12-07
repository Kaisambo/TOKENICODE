const ASTRA: &str = "gpt-6.2-astra";
const SOL: &str = "gpt-6.2-sol";
const TERRA: &str = "gpt-6.1-terra";
const LUNA: &str = "gpt-6-luna";

pub fn resolve_model(incoming: &str, override_model: Option<&str>) -> Result<&'static str, &'static str> {
    if let Some(name) = override_model.filter(|s| !s.is_empty()) {
        return [ASTRA, SOL, TERRA, LUNA].into_iter().find(|&m| m == name).ok_or("unsupported_model");
    }
    let alias = incoming.to_ascii_lowercase();
    Ok(if alias.contains("opus") { SOL } else if alias.contains("haiku") { LUNA } else { TERRA })
}
