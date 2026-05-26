use crate::legacy::CheckResult;
use crate::config::HttpCheckConfig;
use reqwest::Client;

pub async fn run_http_check(
    client: &Client,
    check: &HttpCheckConfig,
) -> CheckResult {
    let response = client.get(&check.url).send().await;

    match response {
        Ok(resp) => {
            let status = resp.status().as_u16();

            if status != check.expected_status {
                return CheckResult {
                    name: check.name.clone(),
                    ok: false,
                    message: format!(
                        "{} Expected status {}, got {}",
                        check.down_message, check.expected_status, status
                    ),
                };
            }

            if let Some(expected_text) = &check.expected_body_contains {
                match resp.text().await {
                    Ok(body) => {
                        if !body.contains(expected_text) {
                            return CheckResult {
                                name: check.name.clone(),
                                ok: false,
                                message: format!(
                                    "{} Body did not contain expected text: {}",
                                    check.down_message, expected_text
                                ),
                            };
                        }
                    }
                    Err(err) => {
                        return CheckResult {
                            name: check.name.clone(),
                            ok: false,
                            message: format!(
                                "{} Could not read response body: {}",
                                check.down_message, err
                            ),
                        };
                    }
                }
            }

            CheckResult {
                name: check.name.clone(),
                ok: true,
                message: format!("{} is OK", check.name),
            }
        }

        Err(err) => CheckResult {
            name: check.name.clone(),
            ok: false,
            message: format!("{} Request failed: {}", check.down_message, err),
        },
    }
}