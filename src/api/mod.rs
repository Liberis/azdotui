pub mod cache;
pub mod models;

use crate::config::Settings;
use crate::utils::error::{AzDoError, Result};
use models::*;
use reqwest::{Client, StatusCode};
use std::time::Duration;
use tracing::{debug, error, info};

use cache::ApiCache;

pub struct AzDoClient {
    client: Client,
    settings: Settings,
    projects_cache: ApiCache<(), Vec<Project>>,
    pipelines_cache: ApiCache<String, Vec<Pipeline>>,
}

impl AzDoClient {
    pub fn new(settings: Settings) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(100)
            .build()
            .map_err(|e| AzDoError::ConfigError(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            client,
            settings,
            projects_cache: ApiCache::new(600, 10), // 10 min TTL, max 10 items
            pipelines_cache: ApiCache::new(600, 100), // 10 min TTL, max 100 items
        })
    }

    pub async fn get_projects(&self) -> Result<Vec<Project>> {
        // Check cache first
        if let Some(cached) = self.projects_cache.get(&()).await {
            debug!("Returning cached projects");
            return Ok(cached);
        }

        info!("Fetching projects from Azure DevOps");
        let url = format!("{}/_apis/projects?api-version=7.0", self.settings.base_url);

        let response = self
            .client
            .get(&url)
            .header("Authorization", self.settings.get_auth_header())
            .send()
            .await?;

        if response.status() != StatusCode::OK {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to fetch projects: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to fetch projects: {} - {}",
                status, error_text
            )));
        }

        let api_response: ApiResponse<Project> = response.json().await?;
        let projects = api_response.value;

        // Cache the result
        self.projects_cache.insert((), projects.clone()).await;

        Ok(projects)
    }

    pub async fn get_pipelines(&self, project_id: &str) -> Result<Vec<Pipeline>> {
        // Check cache first
        let project_id_key = project_id.to_string();
        if let Some(cached) = self.pipelines_cache.get(&project_id_key).await {
            debug!("Returning cached pipelines for project {}", project_id);
            return Ok(cached);
        }

        info!("Fetching pipelines for project {}", project_id);
        let url = format!(
            "{}/_apis/pipelines?api-version=7.0",
            self.get_project_url(project_id)
        );

        let response = self
            .client
            .get(&url)
            .header("Authorization", self.settings.get_auth_header())
            .send()
            .await?;

        if response.status() != StatusCode::OK {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to fetch pipelines: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to fetch pipelines: {} - {}",
                status, error_text
            )));
        }

        let api_response: ApiResponse<Pipeline> = response.json().await?;
        let pipelines = api_response.value;

        // Cache the result
        self.pipelines_cache
            .insert(project_id.to_string(), pipelines.clone())
            .await;

        Ok(pipelines)
    }

    pub async fn get_all_builds(&self, project_id: &str) -> Result<Vec<Build>> {
        info!("Fetching all builds for project {}", project_id);
        let url = format!(
            "{}/_apis/build/builds?api-version=7.0&$top=50",
            self.get_project_url(project_id)
        );

        let response = self
            .client
            .get(&url)
            .header("Authorization", self.settings.get_auth_header())
            .send()
            .await?;

        if response.status() != StatusCode::OK {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to fetch builds: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to fetch builds: {} - {}",
                status, error_text
            )));
        }

        let api_response: ApiResponse<Build> = response.json().await?;
        Ok(api_response.value)
    }

    pub async fn get_build_status(&self, project_id: &str, pipeline_id: u32) -> Result<Vec<Build>> {
        info!(
            "Fetching builds for project {} pipeline {}",
            project_id, pipeline_id
        );
        let url = format!(
            "{}/_apis/build/builds?definitions={}&api-version=7.0&$top=50",
            self.get_project_url(project_id),
            pipeline_id
        );

        let response = self
            .client
            .get(&url)
            .header("Authorization", self.settings.get_auth_header())
            .send()
            .await?;

        if response.status() != StatusCode::OK {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to fetch build status: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to fetch build status: {} - {}",
                status, error_text
            )));
        }

        let api_response: ApiResponse<Build> = response.json().await?;
        Ok(api_response.value)
    }

    pub async fn trigger_pipeline(&self, project_id: &str, pipeline_id: u32, branch: &str) -> Result<()> {
        info!(
            "Triggering pipeline {} on branch {} for project {}",
            pipeline_id, branch, project_id
        );

        // Determine if it's a tag or branch
        let source_branch = if branch.starts_with("refs/") {
            branch.to_string()
        } else if branch.contains("tags/") || branch.starts_with("v") {
            format!("refs/tags/{}", branch)
        } else {
            format!("refs/heads/{}", branch)
        };

        let request_body = TriggerBuildRequest {
            definition: DefinitionReference { id: pipeline_id },
            source_branch,
        };

        let url = format!(
            "{}/_apis/build/builds?api-version=7.0",
            self.get_project_url(project_id)
        );

        let response = self
            .client
            .post(&url)
            .header("Authorization", self.settings.get_auth_header())
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to trigger pipeline: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to trigger pipeline: {} - {}",
                status, error_text
            )));
        }

        info!("Successfully triggered pipeline {}", pipeline_id);
        Ok(())
    }

    pub async fn cancel_build(&self, project_id: &str, build_id: u32) -> Result<()> {
        info!("Cancelling build {} for project {}", build_id, project_id);

        let request_body = CancelBuildRequest {
            status: "Cancelling".to_string(),
        };

        let url = format!(
            "{}/_apis/build/builds/{}?api-version=7.0",
            self.get_project_url(project_id),
            build_id
        );

        let response = self
            .client
            .patch(&url)
            .header("Authorization", self.settings.get_auth_header())
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            error!("Failed to cancel build: {} - {}", status, error_text);
            return Err(AzDoError::ApiError(format!(
                "Failed to cancel build: {} - {}",
                status, error_text
            )));
        }

        info!("Successfully cancelled build {}", build_id);
        Ok(())
    }

    fn get_project_url(&self, project_id: &str) -> String {
        format!("{}/{}", self.settings.base_url, project_id)
    }
}
