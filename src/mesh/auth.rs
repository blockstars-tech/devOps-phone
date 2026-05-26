use anyhow::Context;
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub fn sign_body(secret: &str, body: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(body);
    hex::encode(mac.finalize().into_bytes())
}

pub fn verify_body(secret: &str, body: &[u8], signature_hex: &str) -> anyhow::Result<()> {
    let expected = sign_body(secret, body);
    if expected != signature_hex {
        anyhow::bail!("invalid mesh signature");
    }
    Ok(())
}

pub fn sign_header_value(secret: &str, body: &[u8]) -> anyhow::Result<String> {
    Ok(sign_body(secret, body))
}

pub fn verify_header(secret: &str, body: &[u8], header: Option<&str>) -> anyhow::Result<()> {
    let sig = header.context("missing X-Devopsphone-Signature header")?;
    verify_body(secret, body, sig)
}
