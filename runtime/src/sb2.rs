//! SB2: o project.json já está no formato interno; só resolvemos os nomes dos assets.
use serde_json::Value as J;

pub fn asset_names(item: &J, md5_key: &str, id_key: &str) -> [String; 2] {
    let md5 = item[md5_key].as_str().unwrap_or("").to_string();
    let ext = md5.rsplit('.').next().unwrap_or("");
    let numbered = item[id_key].as_i64().map(|n| format!("{n}.{ext}")).unwrap_or_default();
    [numbered, md5]
}
