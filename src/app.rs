use crate::api::{models::*, AzDoClient};
use crate::events::{InputMode, Pane};
use crate::utils::error::Result;
use crate::utils::tree::{build_tree, TreeNode};
use std::collections::HashMap;

pub struct App {
    pub should_quit: bool,
    pub active_pane: Pane,
    pub input_mode: InputMode,
    pub status_message: String,
    pub api_client: AzDoClient,

    // Projects state
    pub projects: Vec<Project>,
    pub projects_selected: usize,
    pub projects_scroll: usize,

    // Pipelines state
    pub pipelines_tree: Vec<TreeNode<Pipeline>>,
    pub pipelines_selected: usize,
    pub pipelines_scroll: usize,
    pub current_project_id: Option<String>,

    // Builds state
    pub builds_by_category: HashMap<String, Vec<Build>>,
    pub builds_scroll: usize,
    pub current_builds_project_id: Option<String>,

    // Auto-refresh flag
    pub needs_builds_refresh: bool,
}

impl App {
    pub fn new(api_client: AzDoClient) -> Self {
        Self {
            should_quit: false,
            active_pane: Pane::Projects,
            input_mode: InputMode::Normal,
            status_message: "Press Tab to switch panes, q to quit".to_string(),
            api_client,
            projects: Vec::new(),
            projects_selected: 0,
            projects_scroll: 0,
            pipelines_tree: Vec::new(),
            pipelines_selected: 0,
            pipelines_scroll: 0,
            current_project_id: None,
            builds_by_category: HashMap::new(),
            builds_scroll: 0,
            current_builds_project_id: None,
            needs_builds_refresh: false,
        }
    }

    pub async fn load_projects(&mut self) -> Result<()> {
        self.status_message = "Loading projects...".to_string();
        self.projects = self.api_client.get_projects().await?;
        self.status_message = format!("Loaded {} projects", self.projects.len());
        Ok(())
    }

    pub async fn load_pipelines(&mut self, project_id: String) -> Result<()> {
        self.status_message = format!("Loading pipelines for project {}...", project_id);
        let pipelines = self.api_client.get_pipelines(&project_id).await?;

        // Build tree structure from pipelines
        self.pipelines_tree = build_tree(pipelines.clone(), |p| p.folder.clone());

        self.current_project_id = Some(project_id.clone());
        self.pipelines_selected = 0;
        self.pipelines_scroll = 0;
        self.status_message = format!("Loaded {} pipelines", pipelines.len());

        // Also load builds for this project
        self.load_builds(project_id).await?;
        Ok(())
    }

    pub async fn load_builds(&mut self, project_id: String) -> Result<()> {
        let builds = self.api_client.get_all_builds(&project_id).await?;
        self.builds_by_category = Self::categorize_builds(builds);
        self.current_builds_project_id = Some(project_id);
        Ok(())
    }

    pub async fn refresh_builds(&mut self) -> Result<()> {
        if let Some(ref project_id) = self.current_builds_project_id.clone() {
            let builds = self.api_client.get_all_builds(project_id).await?;
            self.builds_by_category = Self::categorize_builds(builds);
        }
        Ok(())
    }

    fn categorize_builds(builds: Vec<Build>) -> HashMap<String, Vec<Build>> {
        let mut categories: HashMap<String, Vec<Build>> = HashMap::new();
        categories.insert("succeeded".to_string(), Vec::new());
        categories.insert("failed".to_string(), Vec::new());
        categories.insert("warning".to_string(), Vec::new());
        categories.insert("queued".to_string(), Vec::new());
        categories.insert("running".to_string(), Vec::new());

        for build in builds {
            let category = match build.status {
                BuildStatus::Completed => match &build.result {
                    Some(BuildResult::Succeeded) => "succeeded",
                    Some(BuildResult::Failed) => "failed",
                    Some(BuildResult::PartiallySucceeded) => "warning",
                    _ => "warning",
                },
                BuildStatus::InProgress => "running",
                BuildStatus::NotStarted => "queued",
                _ => continue,
            };

            if let Some(builds) = categories.get_mut(category) {
                builds.push(build);
            }
        }

        categories
    }

    pub fn navigate_up(&mut self) {
        match self.active_pane {
            Pane::Projects => {
                if self.projects_selected > 0 {
                    self.projects_selected -= 1;
                }
            }
            Pane::Pipelines => {
                if self.pipelines_selected > 0 {
                    self.pipelines_selected -= 1;
                }
            }
            Pane::Builds => {
                if self.builds_scroll > 0 {
                    self.builds_scroll -= 1;
                }
            }
        }
    }

    pub fn navigate_down(&mut self) {
        match self.active_pane {
            Pane::Projects => {
                if self.projects_selected < self.projects.len().saturating_sub(1) {
                    self.projects_selected += 1;
                }
            }
            Pane::Pipelines => {
                let total_items = Self::count_visible_tree_items(&self.pipelines_tree);
                if self.pipelines_selected < total_items.saturating_sub(1) {
                    self.pipelines_selected += 1;
                }
            }
            Pane::Builds => {
                self.builds_scroll += 1;
            }
        }
    }

    pub async fn handle_selection(&mut self) -> Result<()> {
        match self.active_pane {
            Pane::Projects => {
                if let Some(project) = self.projects.get(self.projects_selected) {
                    self.load_pipelines(project.id.clone()).await?;
                }
            }
            Pane::Pipelines => {
                // Toggle expand/collapse for folders
                if let Some(node) = Self::get_tree_node_at_index_mut(&mut self.pipelines_tree, self.pipelines_selected) {
                    node.toggle_expand();
                }
            }
            Pane::Builds => {
                // No selection action for builds
            }
        }
        Ok(())
    }

    pub fn toggle_select(&mut self) {
        if self.active_pane == Pane::Pipelines {
            if let Some(node) = Self::get_tree_node_at_index_mut(&mut self.pipelines_tree, self.pipelines_selected) {
                node.toggle_select();
            }
        }
    }

    pub fn get_selected_pipeline_ids(&self) -> Vec<u32> {
        self.pipelines_tree
            .iter()
            .flat_map(|node| node.get_all_selected())
            .map(|p| p.id)
            .collect()
    }

    pub async fn trigger_selected_pipelines(&mut self, branch: String) -> Result<()> {
        let pipeline_ids = self.get_selected_pipeline_ids();

        if pipeline_ids.is_empty() {
            self.status_message = "No pipelines selected".to_string();
            return Ok(());
        }

        if let Some(ref project_id) = self.current_project_id {
            self.status_message = format!("Triggering {} pipelines...", pipeline_ids.len());

            for pipeline_id in pipeline_ids {
                self.api_client
                    .trigger_pipeline(project_id, pipeline_id, &branch)
                    .await?;
            }

            self.status_message = format!("Successfully triggered pipelines on '{}'", branch);
            self.needs_builds_refresh = true;
        }

        Ok(())
    }

    pub async fn cancel_running_and_queued_builds(&mut self) -> Result<()> {
        if let Some(ref project_id) = self.current_builds_project_id {
            let mut builds_to_cancel = Vec::new();

            if let Some(running) = self.builds_by_category.get("running") {
                builds_to_cancel.extend(running.iter().map(|b| b.id));
            }
            if let Some(queued) = self.builds_by_category.get("queued") {
                builds_to_cancel.extend(queued.iter().map(|b| b.id));
            }

            if builds_to_cancel.is_empty() {
                self.status_message = "No running or queued builds to cancel".to_string();
                return Ok(());
            }

            self.status_message = format!("Cancelling {} builds...", builds_to_cancel.len());

            for build_id in builds_to_cancel {
                self.api_client.cancel_build(project_id, build_id).await?;
            }

            self.status_message = "Successfully cancelled builds".to_string();
            self.needs_builds_refresh = true;
        }

        Ok(())
    }

    fn count_visible_tree_items(nodes: &[TreeNode<Pipeline>]) -> usize {
        let mut count = 0;
        for node in nodes {
            count += 1;
            if node.is_expanded {
                count += Self::count_visible_tree_items(&node.children);
            }
        }
        count
    }

    fn get_tree_node_at_index_mut(
        nodes: &mut [TreeNode<Pipeline>],
        target_index: usize,
    ) -> Option<&mut TreeNode<Pipeline>> {
        let mut current_index = 0;

        for node in nodes.iter_mut() {
            if current_index == target_index {
                return Some(node);
            }
            current_index += 1;

            if node.is_expanded {
                if let Some(found) = Self::get_tree_node_at_index_in_children_mut(&mut node.children, target_index, &mut current_index) {
                    return Some(found);
                }
            }
        }

        None
    }

    fn get_tree_node_at_index_in_children_mut<'a>(
        nodes: &'a mut [TreeNode<Pipeline>],
        target_index: usize,
        current_index: &mut usize,
    ) -> Option<&'a mut TreeNode<Pipeline>> {
        for node in nodes.iter_mut() {
            if *current_index == target_index {
                return Some(node);
            }
            *current_index += 1;

            if node.is_expanded {
                if let Some(found) = Self::get_tree_node_at_index_in_children_mut(&mut node.children, target_index, current_index) {
                    return Some(found);
                }
            }
        }

        None
    }
}
