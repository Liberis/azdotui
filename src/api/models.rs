use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Pipeline {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BuildStatus {
    InProgress,
    Completed,
    Cancelling,
    Postponed,
    NotStarted,
    None,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BuildResult {
    Succeeded,
    PartiallySucceeded,
    Failed,
    Canceled,
    None,
}

#[derive(Debug, Clone)]
pub enum BuildCategory {
    Succeeded,
    Failed,
    Warning,
    Queued,
    Running,
}

impl BuildCategory {
    pub fn as_str(&self) -> &str {
        match self {
            BuildCategory::Succeeded => "Succeeded",
            BuildCategory::Failed => "Failed",
            BuildCategory::Warning => "Warning",
            BuildCategory::Queued => "Queued",
            BuildCategory::Running => "Running",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub id: u32,
    pub build_number: String,
    pub status: BuildStatus,
    #[serde(default)]
    pub result: Option<BuildResult>,
    pub queue_time: Option<DateTime<Utc>>,
    pub start_time: Option<DateTime<Utc>>,
    pub finish_time: Option<DateTime<Utc>>,
    pub definition: BuildDefinition,
}

impl Build {
    pub fn category(&self) -> BuildCategory {
        match self.status {
            BuildStatus::Completed => match &self.result {
                Some(BuildResult::Succeeded) => BuildCategory::Succeeded,
                Some(BuildResult::Failed) => BuildCategory::Failed,
                Some(BuildResult::PartiallySucceeded) => BuildCategory::Warning,
                _ => BuildCategory::Warning,
            },
            BuildStatus::InProgress => BuildCategory::Running,
            BuildStatus::NotStarted => BuildCategory::Queued,
            _ => BuildCategory::Queued,
        }
    }

    pub fn display_time(&self) -> String {
        if let Some(time) = self.queue_time {
            time.format("%Y-%m-%d %H:%M:%S").to_string()
        } else {
            "N/A".to_string()
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuildDefinition {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ApiResponse<T> {
    pub value: Vec<T>,
    #[serde(default)]
    pub count: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerBuildRequest {
    pub definition: DefinitionReference,
    pub source_branch: String,
}

#[derive(Debug, Serialize)]
pub struct DefinitionReference {
    pub id: u32,
}

#[derive(Debug, Serialize)]
pub struct CancelBuildRequest {
    pub status: String,
}
