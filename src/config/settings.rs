use crate::utils::error::{AzDoError, Result};
use std::env;

#[derive(Debug, Clone)]
pub struct Settings {
    pub organization: String,
    pub pat: String,
    pub base_url: String,
}

impl Settings {
    pub fn from_env() -> Result<Self> {
        // Load .env file if it exists
        let _ = dotenvy::dotenv();

        let organization = env::var("AZDO_ORGANIZATION").map_err(|_| {
            AzDoError::ConfigError(
                "AZDO_ORGANIZATION environment variable not set. \
                 Please set it to your Azure DevOps organization name."
                    .to_string(),
            )
        })?;

        let pat = env::var("AZDO_PAT").map_err(|_| {
            AzDoError::ConfigError(
                "AZDO_PAT environment variable not set. \
                 Please set it to your Azure DevOps Personal Access Token."
                    .to_string(),
            )
        })?;

        // Validate that they're not placeholder values
        if organization == "your_organization" || organization.is_empty() {
            return Err(AzDoError::ConfigError(
                "AZDO_ORGANIZATION is set to a placeholder value. \
                 Please provide a valid organization name."
                    .to_string(),
            ));
        }

        if pat == "your_personal_access_token" || pat.is_empty() {
            return Err(AzDoError::ConfigError(
                "AZDO_PAT is set to a placeholder value. \
                 Please provide a valid Personal Access Token."
                    .to_string(),
            ));
        }

        let base_url = format!("https://dev.azure.com/{}", organization);

        Ok(Self {
            organization,
            pat,
            base_url,
        })
    }

    pub fn get_auth_header(&self) -> String {
        let credentials = format!(":{}", self.pat);
        let encoded = base64::encode(credentials.as_bytes());
        format!("Basic {}", encoded)
    }
}

// Add base64 to dependencies if needed
mod base64 {
    pub fn encode(bytes: &[u8]) -> String {
        use std::fmt::Write;
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

        let mut result = String::new();
        let mut i = 0;

        while i < bytes.len() {
            let b1 = bytes[i];
            let b2 = bytes.get(i + 1).copied().unwrap_or(0);
            let b3 = bytes.get(i + 2).copied().unwrap_or(0);

            let _ = write!(
                &mut result,
                "{}{}",
                ALPHABET[(b1 >> 2) as usize] as char,
                ALPHABET[(((b1 & 0x03) << 4) | (b2 >> 4)) as usize] as char,
            );

            if i + 1 < bytes.len() {
                let _ = write!(&mut result, "{}", ALPHABET[(((b2 & 0x0f) << 2) | (b3 >> 6)) as usize] as char);
            } else {
                result.push('=');
            }

            if i + 2 < bytes.len() {
                let _ = write!(&mut result, "{}", ALPHABET[(b3 & 0x3f) as usize] as char);
            } else {
                result.push('=');
            }

            i += 3;
        }

        result
    }
}
