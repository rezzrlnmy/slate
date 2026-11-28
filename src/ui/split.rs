use std::time::Instant;

use crate::engine::document::{DocId, Position};
use crate::engine::session::{SavedSplitDir, SavedSplitNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDir {
    Horizontal, // top / bottom
    Vertical,   // left / right
}

#[derive(Debug, Clone)]
pub struct Pane {
    pub id: PaneId,
    pub tabs: Vec<DocId>,
    pub active_tab: usize,
    pub scroll_y: f32,
    pub scroll_x: f32,
    pub follow_cursor: bool,
    pub last_click_time: Option<Instant>,
    pub last_click_pos: Option<Position>,
    pub click_streak: u8,
}

impl Pane {
    pub fn new(id: PaneId, initial_doc: Option<DocId>) -> Self {
        let tabs = initial_doc.into_iter().collect();
        Self {
            id,
            tabs,
            active_tab: 0,
            scroll_y: 0.0,
            scroll_x: 0.0,
            follow_cursor: false,
            last_click_time: None,
            last_click_pos: None,
            click_streak: 0,
        }
    }

    pub fn active_doc(&self) -> Option<DocId> {
        self.tabs.get(self.active_tab).copied()
    }

    pub fn open_doc(&mut self, doc_id: DocId) {
        if let Some(idx) = self.tabs.iter().position(|&d| d == doc_id) {
            self.active_tab = idx;
        } else {
            if self.tabs.is_empty() {
                self.tabs.push(doc_id);
                self.active_tab = 0;
            } else {
                let insert_at = (self.active_tab + 1).min(self.tabs.len());
                self.tabs.insert(insert_at, doc_id);
                self.active_tab = insert_at;
            }
        }
        self.follow_cursor = true;
    }

    pub fn close_doc(&mut self, doc_id: DocId) {
        if let Some(idx) = self.tabs.iter().position(|&d| d == doc_id) {
            self.tabs.remove(idx);
            if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    pub fn next_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.active_tab = (self.active_tab + 1) % self.tabs.len();
        }
    }

    pub fn prev_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.active_tab = if self.active_tab == 0 {
                self.tabs.len() - 1
            } else {
                self.active_tab - 1
            };
        }
    }
}

#[derive(Debug, Clone)]
pub enum SplitNode {
    Leaf(Pane),
    Split {
        dir: SplitDir,
        ratio: f32,
        first: Box<SplitNode>,
        second: Box<SplitNode>,
    },
}

#[derive(Debug, Clone)]
pub struct SplitTree {
    pub root: SplitNode,
    next_pane_id: u64,
}

impl SplitTree {
    pub fn new(initial_doc: Option<DocId>) -> Self {
        Self {
            root: SplitNode::Leaf(Pane::new(PaneId(1), initial_doc)),
            next_pane_id: 2,
        }
    }

    fn alloc_pane_id(&mut self) -> PaneId {
        let id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        id
    }

    pub fn pane_count(&self) -> usize {
        fn count(node: &SplitNode) -> usize {
            match node {
                SplitNode::Leaf(_) => 1,
                SplitNode::Split { first, second, .. } => count(first) + count(second),
            }
        }
        count(&self.root)
    }

    pub fn pane_ids_in_order(&self) -> Vec<PaneId> {
        let mut ids = Vec::new();
        fn collect(node: &SplitNode, out: &mut Vec<PaneId>) {
            match node {
                SplitNode::Leaf(p) => out.push(p.id),
                SplitNode::Split { first, second, .. } => {
                    collect(first, out);
                    collect(second, out);
                }
            }
        }
        collect(&self.root, &mut ids);
        ids
    }

    pub fn first_pane_id(&self) -> PaneId {
        match &self.root {
            SplitNode::Leaf(p) => p.id,
            SplitNode::Split { first, .. } => {
                let mut cur = first.as_ref();
                loop {
                    match cur {
                        SplitNode::Leaf(p) => return p.id,
                        SplitNode::Split { first, .. } => cur = first.as_ref(),
                    }
                }
            }
        }
    }

    pub fn find_pane(&self, id: PaneId) -> Option<&Pane> {
        fn find(node: &SplitNode, id: PaneId) -> Option<&Pane> {
            match node {
                SplitNode::Leaf(p) => (p.id == id).then_some(p),
                SplitNode::Split { first, second, .. } => {
                    find(first, id).or_else(|| find(second, id))
                }
            }
        }
        find(&self.root, id)
    }

    pub fn find_pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        fn find_mut(node: &mut SplitNode, id: PaneId) -> Option<&mut Pane> {
            match node {
                SplitNode::Leaf(p) => (p.id == id).then_some(p),
                SplitNode::Split { first, second, .. } => {
                    find_mut(first, id).or_else(|| find_mut(second, id))
                }
            }
        }
        find_mut(&mut self.root, id)
    }

    pub fn split_pane(
        &mut self,
        target: PaneId,
        dir: SplitDir,
        initial_doc: Option<DocId>,
    ) -> Option<PaneId> {
        let new_id = self.alloc_pane_id();
        let new_pane = Pane::new(new_id, initial_doc);

        fn insert_split(node: &mut SplitNode, target: PaneId, dir: SplitDir, new_pane: Pane) -> bool {
            match node {
                SplitNode::Leaf(p) if p.id == target => {
                    let old_pane = p.clone();
                    *node = SplitNode::Split {
                        dir,
                        ratio: 0.5,
                        first: Box::new(SplitNode::Leaf(old_pane)),
                        second: Box::new(SplitNode::Leaf(new_pane)),
                    };
                    true
                }
                SplitNode::Leaf(_) => false,
                SplitNode::Split { first, second, .. } => {
                    insert_split(first, target, dir, new_pane.clone())
                        || insert_split(second, target, dir, new_pane)
                }
            }
        }

        if insert_split(&mut self.root, target, dir, new_pane) {
            Some(new_id)
        } else {
            None
        }
    }

    pub fn close_pane(&mut self, target: PaneId) -> Option<PaneId> {
        if self.pane_count() <= 1 {
            return None;
        }

        fn remove(node: SplitNode, target: PaneId) -> (SplitNode, bool) {
            match node {
                SplitNode::Leaf(p) => {
                    let matched = p.id == target;
                    (SplitNode::Leaf(p), matched)
                }
                SplitNode::Split {
                    dir,
                    ratio,
                    first,
                    second,
                } => {
                    if let SplitNode::Leaf(ref p) = *first {
                        if p.id == target {
                            return (*second, true);
                        }
                    }
                    if let SplitNode::Leaf(ref p) = *second {
                        if p.id == target {
                            return (*first, true);
                        }
                    }
                    let (new_first, removed_l) = remove(*first, target);
                    if removed_l {
                        return (
                            SplitNode::Split {
                                dir,
                                ratio,
                                first: Box::new(new_first),
                                second,
                            },
                            true,
                        );
                    }
                    let (new_second, removed_r) = remove(*second, target);
                    (
                        SplitNode::Split {
                            dir,
                            ratio,
                            first: Box::new(new_first),
                            second: Box::new(new_second),
                        },
                        removed_r,
                    )
                }
            }
        }

        let placeholder = SplitNode::Leaf(Pane::new(PaneId(0), None));
        let old_root = std::mem::replace(&mut self.root, placeholder);
        let (new_root, removed) = remove(old_root, target);
        self.root = new_root;
        if removed {
            Some(self.first_pane_id())
        } else {
            None
        }
    }

    #[cfg(test)]
    pub fn remove_doc_everywhere(&mut self, doc_id: DocId) {
        fn walk(node: &mut SplitNode, doc_id: DocId) {
            match node {
                SplitNode::Leaf(p) => p.close_doc(doc_id),
                SplitNode::Split { first, second, .. } => {
                    walk(first, doc_id);
                    walk(second, doc_id);
                }
            }
        }
        walk(&mut self.root, doc_id);
    }

    pub fn is_doc_open_anywhere(&self, doc_id: DocId) -> bool {
        fn walk(node: &SplitNode, doc_id: DocId) -> bool {
            match node {
                SplitNode::Leaf(p) => p.tabs.contains(&doc_id),
                SplitNode::Split { first, second, .. } => {
                    walk(first, doc_id) || walk(second, doc_id)
                }
            }
        }
        walk(&self.root, doc_id)
    }

    pub fn to_saved<F>(&self, doc_key: &F) -> SavedSplitNode
    where
        F: Fn(DocId) -> Option<String>,
    {
        fn save_node<F>(node: &SplitNode, doc_key: &F) -> SavedSplitNode
        where
            F: Fn(DocId) -> Option<String>,
        {
            match node {
                SplitNode::Leaf(p) => SavedSplitNode::Leaf {
                    tabs: p.tabs.iter().filter_map(|&id| doc_key(id)).collect(),
                    active_tab: p.active_tab,
                },
                SplitNode::Split {
                    dir,
                    ratio,
                    first,
                    second,
                } => SavedSplitNode::Split {
                    dir: match dir {
                        SplitDir::Horizontal => SavedSplitDir::Horizontal,
                        SplitDir::Vertical => SavedSplitDir::Vertical,
                    },
                    ratio: *ratio,
                    first: Box::new(save_node(first, doc_key)),
                    second: Box::new(save_node(second, doc_key)),
                },
            }
        }
        save_node(&self.root, doc_key)
    }

    pub fn from_saved<F>(saved: &SavedSplitNode, resolve: &mut F) -> Self
    where
        F: FnMut(&str) -> Option<DocId>,
    {
        fn build<F>(
            saved: &SavedSplitNode,
            next_id: &mut u64,
            resolve: &mut F,
        ) -> SplitNode
        where
            F: FnMut(&str) -> Option<DocId>,
        {
            match saved {
                SavedSplitNode::Leaf { tabs, active_tab } => {
                    let id = PaneId(*next_id);
                    *next_id += 1;
                    let mut pane = Pane::new(id, None);
                    for key in tabs {
                        if let Some(doc_id) = resolve(key) {
                            pane.tabs.push(doc_id);
                        }
                    }
                    if !pane.tabs.is_empty() {
                        pane.active_tab = (*active_tab).min(pane.tabs.len() - 1);
                    }
                    SplitNode::Leaf(pane)
                }
                SavedSplitNode::Split {
                    dir,
                    ratio,
                    first,
                    second,
                } => {
                    let first_node = build(first, next_id, resolve);
                    let second_node = build(second, next_id, resolve);
                    SplitNode::Split {
                        dir: match dir {
                            SavedSplitDir::Horizontal => SplitDir::Horizontal,
                            SavedSplitDir::Vertical => SplitDir::Vertical,
                        },
                        ratio: ratio.clamp(0.15, 0.85),
                        first: Box::new(first_node),
                        second: Box::new(second_node),
                    }
                }
            }
        }

        let mut next_id = 1;
        let root = build(saved, &mut next_id, resolve);
        Self {
            root,
            next_pane_id: next_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_close_panes() {
        let mut tree = SplitTree::new(Some(DocId(1)));
        let p1 = tree.first_pane_id();
        let p2 = tree.split_pane(p1, SplitDir::Vertical, Some(DocId(2))).unwrap();
        let p3 = tree.split_pane(p2, SplitDir::Horizontal, Some(DocId(3))).unwrap();

        assert_eq!(tree.pane_count(), 3);
        assert_eq!(tree.pane_ids_in_order(), vec![p1, p2, p3]);

        tree.remove_doc_everywhere(DocId(2));
        assert_eq!(tree.find_pane(p2).unwrap().active_doc(), None);

        let fallback = tree.close_pane(p2).unwrap();
        assert_eq!(tree.pane_count(), 2);
        assert!(tree.pane_ids_in_order().contains(&fallback));
        assert_eq!(tree.pane_ids_in_order(), vec![p1, p3]);
    }
}
