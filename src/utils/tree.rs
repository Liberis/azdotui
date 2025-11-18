use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct TreeNode<T> {
    pub name: String,
    pub data: Option<T>,
    pub children: Vec<TreeNode<T>>,
    pub is_expanded: bool,
    pub is_selected: bool,
}

impl<T> TreeNode<T> {
    pub fn new(name: String, data: Option<T>) -> Self {
        Self {
            name,
            data,
            children: Vec::new(),
            is_expanded: false,
            is_selected: false,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.data.is_none()
    }

    pub fn toggle_expand(&mut self) {
        if self.is_folder() {
            self.is_expanded = !self.is_expanded;
        }
    }

    pub fn toggle_select(&mut self) {
        self.is_selected = !self.is_selected;
        // Recursively select/deselect children
        for child in &mut self.children {
            child.set_selected(self.is_selected);
        }
    }

    fn set_selected(&mut self, selected: bool) {
        self.is_selected = selected;
        for child in &mut self.children {
            child.set_selected(selected);
        }
    }

    pub fn get_all_selected(&self) -> Vec<&T> {
        let mut selected = Vec::new();
        if self.is_selected {
            if let Some(ref data) = self.data {
                selected.push(data);
            }
        }
        for child in &self.children {
            selected.extend(child.get_all_selected());
        }
        selected
    }
}

/// Build a tree structure from items with paths
pub fn build_tree<T, F>(items: Vec<T>, path_extractor: F) -> Vec<TreeNode<T>>
where
    F: Fn(&T) -> Option<String>,
{
    let mut root_nodes: Vec<TreeNode<T>> = Vec::new();
    let mut folder_map: HashMap<String, usize> = HashMap::new();

    for item in items {
        let path = path_extractor(&item);

        if let Some(folder_path) = path {
            let parts: Vec<&str> = folder_path.split('/').collect();
            insert_into_tree(&mut root_nodes, &mut folder_map, parts, item);
        } else {
            // No folder, add to root
            let name = std::any::type_name::<T>().split("::").last().unwrap_or("Item");
            root_nodes.push(TreeNode::new(name.to_string(), Some(item)));
        }
    }

    root_nodes
}

fn insert_into_tree<T>(
    nodes: &mut Vec<TreeNode<T>>,
    _folder_map: &mut HashMap<String, usize>,
    path_parts: Vec<&str>,
    item: T,
) {
    if path_parts.is_empty() {
        return;
    }

    let current_part = path_parts[0];

    // Find or create the folder node
    let node_idx = nodes.iter().position(|n| n.name == current_part);

    if path_parts.len() == 1 {
        // This is the leaf node (actual item)
        nodes.push(TreeNode::new(current_part.to_string(), Some(item)));
    } else {
        // This is a folder
        let idx = if let Some(idx) = node_idx {
            idx
        } else {
            nodes.push(TreeNode::new(current_part.to_string(), None));
            nodes.len() - 1
        };

        // Recursively insert into children
        let remaining_parts = path_parts[1..].to_vec();
        insert_into_tree(&mut nodes[idx].children, _folder_map, remaining_parts, item);
    }
}
