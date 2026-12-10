//! Reading one account's daily store over the network (flow: docs/ideas/valorant-shop.md).
//! Never put token values or response bodies into errors.

pub use super::cache::Offer;
use super::catalog::{fetch_version, http};
use anyhow::{anyhow, Context};
use base64::Engine;
use serde::Deserialize;
use std::collections::HashMap;

const VP: &str = "85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741";
const SHARD: &str = "ap";
const AUTH_UA: &str = "RiotClient/90.0.0.0 rso-auth";
const PLATFORM_JSON: &str = r#"{"platformType":"PC","platformOS":"Windows","platformOSVersion":"10.0.19042.1.256.64bit","platformChipset":"Unknown"}"#;

pub struct ShopRead {
    pub offers: Vec<Offer>,
    pub new_refresh: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ShopApiError {
    #[error("session rejected")]
    SessionRejected,
    /// Session was rotated but the store could not be read: the new session
    /// must still be saved.
    #[error("{error}")]
    Partial { new_refresh: String, error: anyhow::Error },
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub trait ShopApi {
    fn read(&self, refresh: &str) -> Result<ShopRead, ShopApiError>;
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Storefront {
    skins_panel_layout: Panel,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Panel {
    single_item_store_offers: Vec<StoreOffer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoreOffer {
    #[serde(rename = "OfferID")]
    offer_id: String,
    cost: HashMap<String, u32>,
    #[serde(default)]
    rewards: Vec<Reward>,
}

#[derive(Deserialize)]
struct Reward {
    #[serde(rename = "ItemID")]
    item_id: String,
}

pub fn parse_storefront(json: &str) -> anyhow::Result<Vec<Offer>> {
    let s: Storefront = serde_json::from_str(json).context("store format")?;
    Ok(s.skins_panel_layout
        .single_item_store_offers
        .into_iter()
        .map(|o| Offer {
            skin_level_id: o.rewards.first().map(|r| r.item_id.clone()).unwrap_or(o.offer_id),
            cost_vp: o.cost.get(VP).copied().unwrap_or(0),
        })
        .collect())
}

/// `sub` claim of a JWT (the account id). Signature is not checked: the token
/// came straight from Riot over TLS and is only used to build the URL.
pub fn subject_of_jwt(jwt: &str) -> anyhow::Result<String> {
    let payload = jwt.split('.').nth(1).ok_or_else(|| anyhow!("token format"))?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .map_err(|_| anyhow!("token format"))?;
    #[derive(Deserialize)]
    struct Claims {
        sub: String,
    }
    let c: Claims = serde_json::from_slice(&bytes).map_err(|_| anyhow!("token format"))?;
    Ok(c.sub)
}

/// Real network implementation (VNG shard `ap`).
pub struct HttpShopApi;

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    id_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
struct EntResp {
    entitlements_token: String,
}

fn step<T>(r: reqwest::Result<T>, name: &str) -> anyhow::Result<T> {
    // reqwest errors carry the URL only, never bodies or headers.
    r.map_err(|e| anyhow!("{name}: {}", e.without_url()))
}

impl ShopApi for HttpShopApi {
    fn read(&self, refresh: &str) -> Result<ShopRead, ShopApiError> {
        let c = http()?;
        let resp = step(
            c.post("https://auth.riotgames.com/token")
                .header("User-Agent", AUTH_UA)
                .form(&[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", "riot-client")])
                .send(),
            "auth",
        )?;
        let code = resp.status().as_u16();
        if matches!(code, 400 | 401 | 403) {
            return Err(ShopApiError::SessionRejected);
        }
        let tok: TokenResp = step(step(resp.error_for_status(), "auth")?.json(), "auth")?;
        // From here on the old session is spent: always hand back the new one.
        let new_refresh = tok.refresh_token;
        let offers = (|| -> anyhow::Result<Vec<Offer>> {
            let ent: EntResp = step(
                step(
                    c.post("https://entitlements.auth.riotgames.com/api/token/v1")
                        .bearer_auth(&tok.access_token)
                        .json(&serde_json::json!({}))
                        .send(),
                    "entitlements",
                )?
                .error_for_status(),
                "entitlements",
            )?
            .json()
            .map_err(|_| anyhow!("entitlements format"))?;
            let puuid = subject_of_jwt(&tok.id_token)?;
            let version = fetch_version()?;
            let platform = base64::engine::general_purpose::STANDARD.encode(PLATFORM_JSON);
            let body = step(
                step(
                    c.post(format!("https://pd.{SHARD}.a.pvp.net/store/v3/storefront/{puuid}"))
                        .bearer_auth(&tok.access_token)
                        .header("X-Riot-Entitlements-JWT", &ent.entitlements_token)
                        .header("X-Riot-ClientVersion", version)
                        .header("X-Riot-ClientPlatform", platform)
                        .json(&serde_json::json!({}))
                        .send(),
                    "store",
                )?
                .error_for_status(),
                "store",
            )?
            .text()
            .map_err(|_| anyhow!("store read"))?;
            parse_storefront(&body)
        })();
        match offers {
            Ok(offers) => Ok(ShopRead { offers, new_refresh }),
            Err(e) => Err(ShopApiError::Partial { new_refresh, error: e }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORE: &str = r#"{"SkinsPanelLayout":{"SingleItemStoreOffers":[
      {"OfferID":"s1","Cost":{"85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741":1775},"Rewards":[{"ItemID":"s1"}]},
      {"OfferID":"s2","Cost":{"85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741":875},"Rewards":[{"ItemID":"s2"}]},
      {"OfferID":"s3","Cost":{"85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741":1275},"Rewards":[{"ItemID":"s3"}]},
      {"OfferID":"s4","Cost":{"85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741":2175},"Rewards":[{"ItemID":"s4"}]}
    ]}}"#;

    #[test]
    fn parse_storefront_four_offers() {
        let o = parse_storefront(STORE).unwrap();
        assert_eq!(o.len(), 4);
        assert_eq!(o[0], Offer { skin_level_id: "s1".into(), cost_vp: 1775 });
        assert_eq!(o[3].cost_vp, 2175);
    }

    #[test]
    fn parse_storefront_missing_panel_errors() {
        assert!(parse_storefront(r#"{"FeaturedBundle":{}}"#).is_err());
    }

    #[test]
    fn subject_of_jwt_reads_sub() {
        // header.{"sub":"P-1"}.sig, base64url without padding
        assert_eq!(subject_of_jwt("e30.eyJzdWIiOiJQLTEifQ.x").unwrap(), "P-1");
        assert!(subject_of_jwt("garbage").is_err());
    }
}
