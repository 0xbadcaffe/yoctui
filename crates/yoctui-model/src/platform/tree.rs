//! A directory index over the provider inventory. Walking it never reads disk.
use super::{PlatformFileKind, PlatformInventory, PlatformView, PlatformWorkbench};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceTreeIndex {
    nodes: Arc<[DeviceTreeEntry]>,
    current: usize,
    // One cursor per directory, independent of the .config selection.
    cursors: BTreeMap<usize, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceTreeEntry {
    pub path: PathBuf,
    pub file: Option<usize>,
    parent: usize,
    children: Vec<usize>,
}

impl DeviceTreeIndex {
    fn build(inventory: &PlatformInventory) -> Self {
        let mut nodes = vec![DeviceTreeEntry::default()];
        let mut dirs = BTreeMap::new();
        for (file, item) in inventory.files.iter().enumerate() {
            if item.kind == PlatformFileKind::DotConfig {
                continue;
            }
            let Ok(relative) = item.path.strip_prefix(&item.root) else {
                continue;
            };
            if !inventory.roots.contains(&item.root)
                || !yoctui_utils::is_absolute_normal_path(&item.path)
            {
                continue;
            }
            let mut path = item.root.clone();
            let mut parent = 0;
            for component in std::iter::once(None).chain(
                relative
                    .parent()
                    .into_iter()
                    .flat_map(|p| p.iter().map(Some)),
            ) {
                if let Some(name) = component {
                    path.push(name);
                }
                parent = *dirs
                    .entry((item.root.clone(), path.clone()))
                    .or_insert_with(|| {
                        let id = nodes.len();
                        nodes[parent].children.push(id);
                        nodes.push(DeviceTreeEntry {
                            path: path.clone(),
                            parent,
                            ..Default::default()
                        });
                        id
                    });
            }
            let id = nodes.len();
            nodes[parent].children.push(id);
            nodes.push(DeviceTreeEntry {
                path: item.path.clone(),
                file: Some(file),
                parent,
                ..Default::default()
            });
        }
        // The provider's file list is sorted by path. Group directories first.
        for id in 0..nodes.len() {
            let mut children = std::mem::take(&mut nodes[id].children);
            children.sort_by(|&a, &b| {
                nodes[a]
                    .file
                    .is_some()
                    .cmp(&nodes[b].file.is_some())
                    .then_with(|| nodes[a].path.cmp(&nodes[b].path))
            });
            nodes[id].children = children;
        }
        let mut current = 0;
        while let [id] = nodes[current].children.as_slice() {
            if nodes[*id].file.is_some() {
                break;
            }
            current = *id;
        }
        Self {
            nodes: nodes.into(),
            current,
            cursors: BTreeMap::new(),
        }
    }

    pub fn current(&self) -> Option<&DeviceTreeEntry> {
        self.nodes.get(self.current)
    }
    pub fn parent(&self) -> Option<&DeviceTreeEntry> {
        (self.current != 0).then(|| &self.nodes[self.nodes[self.current].parent])
    }
    pub fn children<'a>(
        &'a self,
        node: &'a DeviceTreeEntry,
    ) -> impl ExactSizeIterator<Item = &'a DeviceTreeEntry> + 'a {
        node.children.iter().map(|&id| &self.nodes[id])
    }
    pub fn selected(&self, selection: usize) -> Option<&DeviceTreeEntry> {
        self.nodes.get(*self.current()?.children.get(selection)?)
    }
}

impl PlatformWorkbench {
    pub(crate) fn load_inventory(&mut self, mut inventory: PlatformInventory) {
        inventory.files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut tree = DeviceTreeIndex::build(&inventory);
        // File offsets are invalid after refresh. Re-anchor by path.
        let selected = self
            .tree
            .selected(self.device_tree_selection)
            .and_then(|prev| tree.nodes.iter().position(|entry| entry.path == prev.path));
        self.device_tree_selection = selected
            .and_then(|id| {
                tree.current = tree.nodes[id].parent;
                tree.nodes[tree.current]
                    .children
                    .iter()
                    .position(|&child| child == id)
            })
            .unwrap_or(0);
        self.tree = tree;
        self.config_selection = 0;
        self.inventory = super::PlatformInventoryState::Available(inventory);
    }

    pub(crate) fn descend(&mut self) -> bool {
        if self.view != PlatformView::DeviceTrees || self.inventory().is_none() {
            return false;
        }
        let Some(&id) = self
            .tree
            .current()
            .and_then(|node| node.children.get(self.device_tree_selection))
        else {
            return false;
        };
        if self.tree.nodes[id].file.is_some() {
            return false;
        }
        self.tree.current = id;
        self.device_tree_selection = self.tree.cursors.get(&id).copied().unwrap_or_default();
        true
    }

    pub(crate) fn ascend(&mut self) {
        if self.view != PlatformView::DeviceTrees
            || self.tree.current == 0
            || self.inventory().is_none()
        {
            return;
        }
        let id = self.tree.current;
        self.tree.cursors.insert(id, self.device_tree_selection);
        self.tree.current = self.tree.nodes[id].parent;
        self.device_tree_selection = self.tree.nodes[self.tree.current]
            .children
            .iter()
            .position(|&v| v == id)
            .unwrap_or(0);
    }
}
