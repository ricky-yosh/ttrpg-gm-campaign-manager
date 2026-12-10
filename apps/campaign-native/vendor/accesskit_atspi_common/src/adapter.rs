// Copyright 2022 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from Chromium's accessibility abstraction.
// Copyright 2017 The Chromium Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use crate::{
    AdapterCallback, CacheEvent, DocumentEvent, Event, ObjectEvent, WindowEvent,
    context::{ActionHandlerNoMut, ActionHandlerWrapper, AppContext, Context},
    filters::filter,
    node::{NodeIdOrRoot, NodeWrapper, PlatformNode, PlatformRoot},
    util::WindowBounds,
};
use accesskit::{ActionHandler, Role, TreeUpdate};
use accesskit_consumer::{FilterResult, FullNodeId, NodeRef, Tree, TreeChangeHandler, TreeState};
use atspi_common::{InterfaceSet, Politeness, State};
use std::fmt::{Debug, Formatter};
use std::{
    collections::HashSet,
    sync::{
        Arc, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
};

struct AdapterChangeHandler<'a> {
    adapter: &'a Adapter,
    added_nodes: HashSet<FullNodeId>,
    removed_nodes: HashSet<FullNodeId>,
    reconciled_subtrees: HashSet<FullNodeId>,
    checked_text_change: HashSet<FullNodeId>,
    selection_changed: HashSet<FullNodeId>,
}

impl<'a> AdapterChangeHandler<'a> {
    fn new(adapter: &'a Adapter) -> Self {
        Self {
            adapter,
            added_nodes: HashSet::new(),
            removed_nodes: HashSet::new(),
            reconciled_subtrees: HashSet::new(),
            checked_text_change: HashSet::new(),
            selection_changed: HashSet::new(),
        }
    }

    fn add_node(&mut self, node: &NodeRef) {
        let id = node.id();
        if self.added_nodes.contains(&id) {
            return;
        }
        self.added_nodes.insert(id);

        let role = node.role();
        let is_root = node.is_root();
        let wrapper = NodeWrapper(node);
        let interfaces = wrapper.interfaces();
        self.adapter.register_interfaces(node.id(), interfaces);
        self.adapter.emit_cache_added(node.id());
        if is_root && role == Role::Window {
            let adapter_index = self
                .adapter
                .context
                .read_app_context()
                .adapter_index(self.adapter.id)
                .unwrap();
            self.adapter.window_created(adapter_index, node.id());
        }

        let live = wrapper.live();
        if live != Politeness::None {
            if let Some(name) = wrapper.name() {
                self.adapter
                    .emit_object_event(node.id(), ObjectEvent::Announcement(name, live));
            }
        }
        if let Some(true) = node.is_selected() {
            self.enqueue_selection_changed_if_needed(node);
        }
    }

    fn add_subtree(&mut self, node: &NodeRef) {
        self.add_node(node);
        for child in node.filtered_children(&filter) {
            self.add_subtree(&child);
        }
    }

    fn remove_node(&mut self, node: &NodeRef) {
        let id = node.id();
        if self.removed_nodes.contains(&id) {
            return;
        }
        self.removed_nodes.insert(id);

        let role = node.role();
        let is_root = node.is_root();
        let wrapper = NodeWrapper(node);
        if is_root && role == Role::Window {
            self.adapter.window_destroyed(node.id());
        }
        self.adapter
            .emit_object_event(node.id(), ObjectEvent::StateChanged(State::Defunct, true));
        self.adapter.emit_cache_removed(node.id());
        self.adapter
            .unregister_interfaces(node.id(), wrapper.interfaces());
        if let Some(true) = node.is_selected() {
            self.enqueue_selection_changed_if_needed(node);
        }
    }

    fn remove_subtree(&mut self, node: &NodeRef) {
        for child in node.filtered_children(&filter) {
            self.remove_subtree(&child);
        }
        self.remove_node(node);
    }

    /// Find the nearest clipping root whose filtered descendants can change
    /// when this node's geometry or child order changes. Walk raw parents so
    /// transparent/ignored ancestors do not hide an intervening clip. Prefer
    /// a clipping parent over the node itself: the parent subtree also covers
    /// sibling-based inclusion changes for the updated node.
    fn clipping_root(node: &NodeRef) -> FullNodeId {
        let mut parent = node.parent();
        while let Some(candidate) = parent {
            if candidate.data().clips_children() {
                return candidate.id();
            }
            parent = candidate.parent();
        }
        if node.data().clips_children() {
            return node.id();
        }
        node.id()
    }

    /// Reconcile the changed node's nearest clipping subtree against the old
    /// and new filtered trees. Geometry can move unchanged descendants under
    /// transparent ExcludeNode ancestors; child-list changes can alter the
    /// sibling allowance used by common_filter. AccessKit only reports the
    /// changed node, so these derived inclusion changes need explicit cache
    /// and interface registration updates.
    fn reconcile_clip_descendants(
        &mut self,
        old: &NodeRef,
        new: &NodeRef,
        old_root: FullNodeId,
        new_root: FullNodeId,
    ) {
        fn collect(node: &NodeRef, ids: &mut Vec<FullNodeId>, seen: &mut HashSet<FullNodeId>) {
            for child in node.filtered_children(&filter) {
                let id = child.id();
                if seen.insert(id) {
                    ids.push(id);
                    collect(&child, ids, seen);
                }
            }
        }

        // A TreeUpdate may report several changed descendants in one clipped
        // subtree. The tree is already in its new state for every callback;
        // reconcile that root once per update instead of walking it per row.
        let mut roots = HashSet::new();
        let mut fresh_roots = Vec::new();
        for root in [old_root, new_root] {
            if roots.insert(root) && self.reconciled_subtrees.insert(root) {
                fresh_roots.push(root);
            }
        }
        if fresh_roots.is_empty() {
            return;
        }

        let mut old_ids = Vec::new();
        let mut old_seen = HashSet::new();
        for root in &fresh_roots {
            if let Some(node) = old.tree_state.node_by_id(*root) {
                collect(&node, &mut old_ids, &mut old_seen);
            }
        }
        let mut new_ids = Vec::new();
        let mut new_seen = HashSet::new();
        for root in &fresh_roots {
            if let Some(node) = new.tree_state.node_by_id(*root) {
                collect(&node, &mut new_ids, &mut new_seen);
            }
        }

        fn raw_depth(state: &TreeState, id: FullNodeId) -> usize {
            let mut depth = 0;
            let mut current = state.node_by_id(id);
            while let Some(node) = current {
                depth += 1;
                current = node.parent();
            }
            depth
        }

        // Remove child-before-parent, preserving the existing defunct/cache/
        // interface event sequence. Normal node_removed callbacks deduplicate
        // against these transitions through removed_nodes.
        // Root collection order is intentionally unspecified: old and new
        // clipping roots can be nested, and a descendant collected from the
        // first root can precede its parent collected from the second. Sort
        // by raw tree depth while retaining traversal order for siblings.
        // Only actual transitions need depth ordering; unchanged descendants
        // are filtered before the sort, and each depth is computed once.
        old_ids.retain(|id| {
            old.tree_state
                .node_by_id(*id)
                .is_some_and(|previous| filter(&previous) == FilterResult::Include)
                && !new
                    .tree_state
                    .node_by_id(*id)
                    .is_some_and(|next| filter(&next) == FilterResult::Include)
        });
        old_ids.sort_by_cached_key(|id| std::cmp::Reverse(raw_depth(old.tree_state, *id)));
        for id in old_ids {
            if let Some(previous) = old.tree_state.node_by_id(id) {
                self.remove_node(&previous);
            }
        }

        // Add parent-before-child. added_nodes deduplicates normal node_added
        // callbacks and overlapping old/new roots within this TreeUpdate.
        // As above, additions must be parent-first even when overlapping roots
        // were collected inner-before-outer.
        new_ids.retain(|id| {
            new.tree_state
                .node_by_id(*id)
                .is_some_and(|next| filter(&next) == FilterResult::Include)
                && !old
                    .tree_state
                    .node_by_id(*id)
                    .is_some_and(|previous| filter(&previous) == FilterResult::Include)
        });
        new_ids.sort_by_cached_key(|id| raw_depth(new.tree_state, *id));
        for id in new_ids {
            if let Some(next) = new.tree_state.node_by_id(id) {
                self.add_node(&next);
            }
        }
    }

    fn emit_text_change_if_needed_parent(&mut self, old_node: &NodeRef, new_node: &NodeRef) {
        if !new_node.supports_text_ranges() || !old_node.supports_text_ranges() {
            return;
        }
        let id = new_node.id();
        if self.checked_text_change.contains(&id) {
            return;
        }
        self.checked_text_change.insert(id);
        let old_text = old_node.document_range().text();
        let new_text = new_node.document_range().text();

        let mut old_chars = old_text.chars();
        let mut new_chars = new_text.chars();
        let mut prefix_usv_count = 0;
        let mut prefix_byte_count = 0;
        loop {
            match (old_chars.next(), new_chars.next()) {
                (Some(old_char), Some(new_char)) if old_char == new_char => {
                    prefix_usv_count += 1;
                    prefix_byte_count += new_char.len_utf8();
                }
                (None, None) => return,
                _ => break,
            }
        }

        let suffix_byte_count = old_text[prefix_byte_count..]
            .chars()
            .rev()
            .zip(new_text[prefix_byte_count..].chars().rev())
            .take_while(|(old_char, new_char)| old_char == new_char)
            .fold(0, |count, (c, _)| count + c.len_utf8());

        let old_content = &old_text[prefix_byte_count..old_text.len() - suffix_byte_count];
        if let Ok(length) = old_content.chars().count().try_into() {
            if length > 0 {
                self.adapter.emit_object_event(
                    id,
                    ObjectEvent::TextRemoved {
                        start_index: prefix_usv_count,
                        length,
                        content: old_content.to_string(),
                    },
                );
            }
        }

        let new_content = &new_text[prefix_byte_count..new_text.len() - suffix_byte_count];
        if let Ok(length) = new_content.chars().count().try_into() {
            if length > 0 {
                self.adapter.emit_object_event(
                    id,
                    ObjectEvent::TextInserted {
                        start_index: prefix_usv_count,
                        length,
                        content: new_content.to_string(),
                    },
                );
            }
        }
    }

    fn emit_text_change_if_needed(&mut self, old_node: &NodeRef, new_node: &NodeRef) {
        if let Role::TextRun | Role::GenericContainer = new_node.role() {
            if let (Some(old_parent), Some(new_parent)) = (
                old_node.filtered_parent(&filter),
                new_node.filtered_parent(&filter),
            ) {
                self.emit_text_change_if_needed_parent(&old_parent, &new_parent);
            }
        } else {
            self.emit_text_change_if_needed_parent(old_node, new_node);
        }
    }

    fn emit_text_selection_change(&self, old_node: Option<&NodeRef>, new_node: &NodeRef) {
        if !new_node.supports_text_ranges() {
            return;
        }
        let Some(old_node) = old_node else {
            if let Some(selection) = new_node.text_selection() {
                if !selection.is_degenerate() {
                    self.adapter
                        .emit_object_event(new_node.id(), ObjectEvent::TextSelectionChanged);
                }
            }
            if let Some(selection_focus) = new_node.text_selection_focus() {
                if let Ok(offset) = selection_focus.to_global_usv_index().try_into() {
                    self.adapter
                        .emit_object_event(new_node.id(), ObjectEvent::CaretMoved(offset));
                }
            }
            return;
        };
        if !old_node.is_focused() || new_node.raw_text_selection() == old_node.raw_text_selection()
        {
            return;
        }

        if let Some(selection) = new_node.text_selection() {
            if !selection.is_degenerate()
                || old_node
                    .text_selection()
                    .map(|selection| !selection.is_degenerate())
                    .unwrap_or(false)
            {
                self.adapter
                    .emit_object_event(new_node.id(), ObjectEvent::TextSelectionChanged);
            }
        }

        let old_caret_position = old_node
            .raw_text_selection()
            .map(|selection| selection.focus);
        let new_caret_position = new_node
            .raw_text_selection()
            .map(|selection| selection.focus);
        if old_caret_position != new_caret_position {
            if let Some(selection_focus) = new_node.text_selection_focus() {
                if let Ok(offset) = selection_focus.to_global_usv_index().try_into() {
                    self.adapter
                        .emit_object_event(new_node.id(), ObjectEvent::CaretMoved(offset));
                }
            }
        }
    }

    fn enqueue_selection_changed_if_needed_parent(&mut self, node: NodeRef) {
        if !node.is_container_with_selectable_children() {
            return;
        }
        let id = node.id();
        if self.selection_changed.contains(&id) {
            return;
        }
        self.selection_changed.insert(id);
    }

    fn enqueue_selection_changed_if_needed(&mut self, node: &NodeRef) {
        if !node.is_item_like() {
            return;
        }
        if let Some(node) = node.selection_container(&filter) {
            self.enqueue_selection_changed_if_needed_parent(node);
        }
    }

    fn emit_selection_changed(&mut self) {
        for id in self.selection_changed.iter() {
            if self.removed_nodes.contains(id) {
                continue;
            }
            self.adapter
                .emit_object_event(*id, ObjectEvent::SelectionChanged);
        }
    }
}

impl TreeChangeHandler for AdapterChangeHandler<'_> {
    fn node_added(&mut self, node: &NodeRef) {
        if filter(node) == FilterResult::Include {
            self.add_node(node);
        }
    }

    fn node_updated(&mut self, old_node: &NodeRef, new_node: &NodeRef) {
        self.emit_text_change_if_needed(old_node, new_node);
        let filter_old = filter(old_node);
        let filter_new = filter(new_node);
        let old_data = old_node.data();
        let new_data = new_node.data();
        let geometry_changed = old_data.bounds() != new_data.bounds()
            || old_data.transform() != new_data.transform()
            || old_data.clips_children() != new_data.clips_children();
        let child_order_changed = old_node.child_ids().ne(new_node.child_ids());
        let filtered_membership_may_change =
            geometry_changed || child_order_changed || filter_old != filter_new;

        if filter_new != filter_old {
            if filter_new == FilterResult::Include {
                if filter_old == FilterResult::ExcludeSubtree {
                    self.add_subtree(new_node);
                } else {
                    self.add_node(new_node);
                }
            } else if filter_old == FilterResult::Include {
                if filter_new == FilterResult::ExcludeSubtree {
                    self.remove_subtree(old_node);
                } else {
                    self.remove_node(old_node);
                }
            }
        } else if filter_new == FilterResult::Include {
            let old_wrapper = NodeWrapper(old_node);
            let new_wrapper = NodeWrapper(new_node);
            let old_interfaces = old_wrapper.interfaces();
            let new_interfaces = new_wrapper.interfaces();
            let kept_interfaces = old_interfaces & new_interfaces;
            self.adapter
                .unregister_interfaces(new_wrapper.id(), old_interfaces ^ kept_interfaces);
            self.adapter
                .register_interfaces(new_node.id(), new_interfaces ^ kept_interfaces);
        }

        if filtered_membership_may_change {
            // Reconcile the nearest old/new clipping roots. If there is no
            // clipping ancestor, the changed node's own descendants can still
            // inherit its transform; the root itself is the bounded scope.
            let old_root = Self::clipping_root(old_node);
            let new_root = Self::clipping_root(new_node);
            self.reconcile_clip_descendants(old_node, new_node, old_root, new_root);
        }

        if filter_new == FilterResult::Include && filter_old == FilterResult::Include {
            let old_wrapper = NodeWrapper(old_node);
            let new_wrapper = NodeWrapper(new_node);
            let bounds = *self.adapter.context.read_root_window_bounds();
            new_wrapper.notify_changes(&bounds, self.adapter, &old_wrapper);
            self.emit_text_selection_change(Some(old_node), new_node);
            if new_node.is_selected() != old_node.is_selected() {
                self.enqueue_selection_changed_if_needed(new_node);
            }
        }
    }

    fn focus_moved(&mut self, old_node: Option<&NodeRef>, new_node: Option<&NodeRef>) {
        if let (None, Some(new_node)) = (old_node, new_node) {
            if let Some(root_window) = root_window(new_node.tree_state) {
                self.adapter.window_activated(&NodeWrapper(&root_window));
            }
        } else if let (Some(old_node), None) = (old_node, new_node) {
            if let Some(root_window) = root_window(old_node.tree_state) {
                self.adapter.window_deactivated(&NodeWrapper(&root_window));
            }
        }
        if let Some(node) = new_node {
            self.adapter
                .emit_object_event(node.id(), ObjectEvent::StateChanged(State::Focused, true));
            self.emit_text_selection_change(None, node);
        }
        if let Some(node) = old_node {
            self.adapter
                .emit_object_event(node.id(), ObjectEvent::StateChanged(State::Focused, false));
        }
    }

    fn node_removed(&mut self, node: &NodeRef) {
        if filter(node) == FilterResult::Include {
            self.remove_node(node);
        }
    }
}

static NEXT_ADAPTER_ID: AtomicUsize = AtomicUsize::new(0);

/// If you use this function, you must ensure that only one adapter at a time
/// has a given ID.
pub fn next_adapter_id() -> usize {
    NEXT_ADAPTER_ID.fetch_add(1, Ordering::Relaxed)
}

pub struct Adapter {
    id: usize,
    callback: Box<dyn AdapterCallback + Send + Sync>,
    context: Arc<Context>,
}

impl Debug for Adapter {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Adapter")
            .field("id", &self.id)
            .field("callback", &"AdapterCallback")
            .field("context", &self.context)
            .finish()
    }
}

impl Adapter {
    pub fn new(
        app_context: &Arc<RwLock<AppContext>>,
        callback: impl 'static + AdapterCallback + Send + Sync,
        initial_state: TreeUpdate,
        is_window_focused: bool,
        root_window_bounds: WindowBounds,
        action_handler: impl 'static + ActionHandler + Send,
    ) -> Self {
        let id = next_adapter_id();
        Self::with_id(
            id,
            app_context,
            callback,
            initial_state,
            is_window_focused,
            root_window_bounds,
            action_handler,
        )
    }

    pub fn with_id(
        id: usize,
        app_context: &Arc<RwLock<AppContext>>,
        callback: impl 'static + AdapterCallback + Send + Sync,
        initial_state: TreeUpdate,
        is_window_focused: bool,
        root_window_bounds: WindowBounds,
        action_handler: impl 'static + ActionHandler + Send,
    ) -> Self {
        Self::with_wrapped_action_handler(
            id,
            app_context,
            callback,
            initial_state,
            is_window_focused,
            root_window_bounds,
            Arc::new(ActionHandlerWrapper::new(action_handler)),
        )
    }

    /// This is an implementation detail of `accesskit_unix`, required for
    /// robust state transitions with minimal overhead.
    pub fn with_wrapped_action_handler(
        id: usize,
        app_context: &Arc<RwLock<AppContext>>,
        callback: impl 'static + AdapterCallback + Send + Sync,
        initial_state: TreeUpdate,
        is_window_focused: bool,
        root_window_bounds: WindowBounds,
        action_handler: Arc<dyn ActionHandlerNoMut + Send + Sync>,
    ) -> Self {
        let tree = Tree::new(initial_state, is_window_focused);
        let focus_id = tree.state().focus().map(|node| node.id());
        let context = Context::new(app_context, tree, action_handler, root_window_bounds);
        context.write_app_context().push_adapter(id, &context);
        let adapter = Self {
            id,
            callback: Box::new(callback),
            context,
        };
        adapter.register_tree();
        if let Some(id) = focus_id {
            adapter.emit_object_event(id, ObjectEvent::StateChanged(State::Focused, true));
        }
        adapter
    }

    fn register_tree(&self) {
        fn add_children(node: NodeRef<'_>, to_add: &mut Vec<(FullNodeId, InterfaceSet)>) {
            for child in node.filtered_children(&filter) {
                let child_id = child.id();
                let wrapper = NodeWrapper(&child);
                let interfaces = wrapper.interfaces();
                to_add.push((child_id, interfaces));
                add_children(child, to_add);
            }
        }

        let mut objects_to_add = Vec::new();

        let (adapter_index, root_id) = {
            let tree = self.context.read_tree();
            let tree_state = tree.state();
            let mut app_context = self.context.write_app_context();
            app_context.toolkit_name = Some(tree_state.toolkit_name().to_string());
            app_context.toolkit_version = tree_state.toolkit_version().map(|s| s.to_string());
            let adapter_index = app_context.adapter_index(self.id).unwrap();
            let root = tree_state.root();
            let root_id = root.id();
            let wrapper = NodeWrapper(&root);
            objects_to_add.push((root_id, wrapper.interfaces()));
            add_children(root, &mut objects_to_add);
            (adapter_index, root_id)
        };

        for (id, interfaces) in objects_to_add {
            self.register_interfaces(id, interfaces);
            if id == root_id {
                self.window_created(adapter_index, id);
            }
        }
    }

    pub fn platform_node(&self, id: FullNodeId) -> PlatformNode {
        PlatformNode::new(&self.context, self.id, id)
    }

    pub fn root_id(&self) -> FullNodeId {
        self.context.read_tree().state().root_id()
    }

    pub fn platform_root(&self) -> PlatformRoot {
        PlatformRoot::new(&self.context.app_context)
    }

    fn register_interfaces(&self, id: FullNodeId, new_interfaces: InterfaceSet) {
        self.callback.register_interfaces(self, id, new_interfaces);
    }

    fn unregister_interfaces(&self, id: FullNodeId, old_interfaces: InterfaceSet) {
        self.callback
            .unregister_interfaces(self, id, old_interfaces);
    }

    pub(crate) fn emit_object_event(&self, target: FullNodeId, event: ObjectEvent) {
        let target = NodeIdOrRoot::Node(target);
        self.callback
            .emit_event(self, Event::Object { target, event });
    }

    fn emit_root_object_event(&self, event: ObjectEvent) {
        let target = NodeIdOrRoot::Root;
        self.callback
            .emit_event(self, Event::Object { target, event });
    }

    pub(crate) fn emit_document_event(&self, target: FullNodeId, event: DocumentEvent) {
        self.callback
            .emit_event(self, Event::Document { target, event });
    }

    fn emit_cache_added(&self, target: FullNodeId) {
        self.callback
            .emit_event(self, Event::Cache(CacheEvent::Added(target)));
    }

    fn emit_cache_removed(&self, target: FullNodeId) {
        self.callback
            .emit_event(self, Event::Cache(CacheEvent::Removed(target)));
    }

    pub fn set_root_window_bounds(&mut self, new_bounds: WindowBounds) {
        let mut bounds = self.context.root_window_bounds.write().unwrap();
        *bounds = new_bounds;
    }

    pub fn update(&mut self, update: TreeUpdate) {
        let mut handler = AdapterChangeHandler::new(self);
        let mut tree = self.context.tree.write().unwrap();
        tree.update_and_process_changes(update, &mut handler);
        drop(tree);
        handler.emit_selection_changed();
    }

    pub fn update_window_focus_state(&mut self, is_focused: bool) {
        let mut handler = AdapterChangeHandler::new(self);
        let mut tree = self.context.tree.write().unwrap();
        tree.update_host_focus_state_and_process_changes(is_focused, &mut handler);
    }

    fn window_created(&self, adapter_index: usize, window: FullNodeId) {
        self.emit_root_object_event(ObjectEvent::ChildAdded(adapter_index, window));
    }

    fn window_activated(&self, window: &NodeWrapper<'_>) {
        self.callback.emit_event(
            self,
            Event::Window {
                target: window.id(),
                name: window.name().unwrap_or_default(),
                event: WindowEvent::Activated,
            },
        );
        self.emit_object_event(window.id(), ObjectEvent::StateChanged(State::Active, true));
        self.emit_root_object_event(ObjectEvent::ActiveDescendantChanged(window.id()));
    }

    fn window_deactivated(&self, window: &NodeWrapper<'_>) {
        self.callback.emit_event(
            self,
            Event::Window {
                target: window.id(),
                name: window.name().unwrap_or_default(),
                event: WindowEvent::Deactivated,
            },
        );
        self.emit_object_event(window.id(), ObjectEvent::StateChanged(State::Active, false));
    }

    fn window_destroyed(&self, window: FullNodeId) {
        self.emit_root_object_event(ObjectEvent::ChildRemoved(window));
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn is_window_focused(&self) -> bool {
        self.context.read_tree().state().is_host_focused()
    }

    pub fn root_window_bounds(&self) -> WindowBounds {
        *self.context.read_root_window_bounds()
    }

    /// This is an implementation detail of `accesskit_unix`, required for
    /// robust state transitions with minimal overhead.
    pub fn wrapped_action_handler(&self) -> Arc<dyn ActionHandlerNoMut + Send + Sync> {
        Arc::clone(&self.context.action_handler)
    }
}

fn root_window(current_state: &TreeState) -> Option<NodeRef<'_>> {
    const WINDOW_ROLES: &[Role] = &[Role::AlertDialog, Role::Dialog, Role::Window];
    let root = current_state.root();
    if WINDOW_ROLES.contains(&root.role()) {
        Some(root)
    } else {
        None
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        let root_id = self.context.read_tree().state().root_id();
        self.window_destroyed(root_id);
        // Note: We deliberately do the following here, not in a Drop
        // implementation on context, because AppContext owns a second
        // strong reference to Context, and we need that to be released.
        self.context.write_app_context().remove_adapter(self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::{Adapter, AdapterChangeHandler};
    use crate::{AdapterCallback, AppContext, CacheEvent, Event, InterfaceSet, WindowBounds};
    use accesskit::{
        ActionHandler, ActionRequest, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate,
    };
    use accesskit_consumer::{FullNodeId, Tree, TreeChangeHandler};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum CacheOp {
        Added(FullNodeId),
        Removed(FullNodeId),
    }

    struct CapturingCallback {
        ops: Arc<Mutex<Vec<CacheOp>>>,
    }

    impl AdapterCallback for CapturingCallback {
        fn register_interfaces(&self, _: &Adapter, _: FullNodeId, _: InterfaceSet) {}
        fn unregister_interfaces(&self, _: &Adapter, _: FullNodeId, _: InterfaceSet) {}
        fn emit_event(&self, _: &Adapter, event: Event) {
            let mut ops = self.ops.lock().unwrap();
            match event {
                Event::Cache(CacheEvent::Added(id)) => ops.push(CacheOp::Added(id)),
                Event::Cache(CacheEvent::Removed(id)) => ops.push(CacheOp::Removed(id)),
                _ => {}
            }
        }
    }

    struct NoOpActionHandler;
    impl ActionHandler for NoOpActionHandler {
        fn do_action(&mut self, _request: ActionRequest) {}
    }

    fn with_children(role: Role, children: &[NodeId]) -> Node {
        let mut node = Node::new(role);
        node.set_children(children.to_vec());
        node
    }

    fn build(initial: TreeUpdate) -> (Adapter, Arc<Mutex<Vec<CacheOp>>>) {
        let ops = Arc::new(Mutex::new(Vec::new()));
        let app_context = AppContext::new(None);
        let adapter = Adapter::new(
            &app_context,
            CapturingCallback { ops: ops.clone() },
            initial,
            false,
            WindowBounds::default(),
            NoOpActionHandler,
        );
        (adapter, ops)
    }

    fn initial_tree() -> TreeUpdate {
        TreeUpdate {
            nodes: vec![
                (NodeId(0), with_children(Role::Window, &[NodeId(1)])),
                (NodeId(1), Node::new(Role::Button)),
            ],
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        }
    }

    fn update(nodes: Vec<(NodeId, Node)>) -> TreeUpdate {
        TreeUpdate {
            nodes,
            tree: None,
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        }
    }

    // Regression: nested old/new clipping roots are collected inner-first.
    // Reversing that union order alone can unregister the inner parent before
    // descendants that became clipped when a sibling moved to the outer root.
    #[test]
    fn nested_clip_root_reconciliation_removes_descendants_before_parent() {
        fn fixture(moved: bool) -> TreeUpdate {
            fn children(role: Role, ids: &[NodeId]) -> Node {
                with_children(role, ids)
            }
            let mut outer = children(
                Role::ScrollView,
                if moved {
                    &[NodeId(2), NodeId(5)]
                } else {
                    &[NodeId(2)]
                },
            );
            outer.set_bounds(Rect::new(0., 0., 500., 500.));
            outer.set_clips_children();

            let mut inner = children(
                Role::ScrollView,
                if moved {
                    &[NodeId(3)]
                } else {
                    &[NodeId(3), NodeId(5)]
                },
            );
            inner.set_bounds(if moved {
                Rect::new(600., 600., 700., 700.)
            } else {
                Rect::new(20., 20., 120., 120.)
            });
            inner.set_clips_children();

            let mut group = children(Role::Group, &[NodeId(4)]);
            group.set_bounds(Rect::new(30., 30., 60., 60.));
            let mut button = Node::new(Role::Button);
            button.set_bounds(Rect::new(35., 35., 55., 55.));
            let mut transparent = Node::new(Role::GenericContainer);
            transparent.set_bounds(if moved {
                Rect::new(110., 110., 150., 150.)
            } else {
                Rect::new(40., 40., 80., 80.)
            });
            TreeUpdate {
                nodes: vec![
                    (NodeId(0), with_children(Role::Window, &[NodeId(1)])),
                    (NodeId(1), outer),
                    (NodeId(2), inner),
                    (NodeId(3), group),
                    (NodeId(4), button),
                    (NodeId(5), transparent),
                ],
                tree: Some(TreeInfo::new(NodeId(0))),
                tree_id: TreeId::ROOT,
                focus: NodeId(0),
            }
        }

        let old_update = fixture(false);
        let new_update = fixture(true);
        let (adapter, ops) = build(old_update.clone());
        ops.lock().unwrap().clear();
        let old_tree = Tree::new(old_update, false);
        let new_tree = Tree::new(new_update, false);
        let old_node = old_tree
            .state()
            .node_by_tree_local_id(NodeId(5), TreeId::ROOT)
            .unwrap();
        let new_node = new_tree
            .state()
            .node_by_tree_local_id(NodeId(5), TreeId::ROOT)
            .unwrap();

        // The callback is for node 5, whose nearest old clip is node 2 and
        // nearest new clip is node 1. This is a valid callback ordering: tree
        // updates enumerate changed nodes from hash sets, not tree order.
        let mut handler = AdapterChangeHandler::new(&adapter);
        handler.node_updated(&old_node, &new_node);
        let removed: Vec<_> = ops
            .lock()
            .unwrap()
            .iter()
            .filter_map(|op| match op {
                CacheOp::Removed(id) => Some(*id),
                _ => None,
            })
            .collect();
        let expected = [4, 3, 2].map(|local_id| {
            old_tree
                .state()
                .node_by_tree_local_id(NodeId(local_id), TreeId::ROOT)
                .unwrap()
                .id()
        });
        assert_eq!(removed, expected);

        // Reverse the move to exercise overlapping roots during insertion:
        // outer is collected first, then inner, so stable depth ordering must
        // publish the inner viewport before its included descendants.
        let old_update = fixture(true);
        let new_update = fixture(false);
        let (adapter, ops) = build(old_update.clone());
        ops.lock().unwrap().clear();
        let old_tree = Tree::new(old_update, false);
        let new_tree = Tree::new(new_update, false);
        let old_node = old_tree
            .state()
            .node_by_tree_local_id(NodeId(5), TreeId::ROOT)
            .unwrap();
        let new_node = new_tree
            .state()
            .node_by_tree_local_id(NodeId(5), TreeId::ROOT)
            .unwrap();
        let mut handler = AdapterChangeHandler::new(&adapter);
        handler.node_updated(&old_node, &new_node);
        let added: Vec<_> = ops
            .lock()
            .unwrap()
            .iter()
            .filter_map(|op| match op {
                CacheOp::Added(id) => Some(*id),
                _ => None,
            })
            .collect();
        let expected = [2, 3, 4].map(|local_id| {
            new_tree
                .state()
                .node_by_tree_local_id(NodeId(local_id), TreeId::ROOT)
                .unwrap()
                .id()
        });
        assert_eq!(added, expected);
    }

    // Regression: a scroll viewport-only TreeUpdate must reconcile the
    // registered AT-SPI objects with dynamically filtered child geometry.
    #[test]
    fn clipped_scroll_transform_updates_objects_for_newly_visible_children() {
        use accesskit::{Affine, Rect};
        use atspi_common::Interface;
        use std::collections::HashSet;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Transition {
            Registered(FullNodeId),
            Unregistered(FullNodeId),
            CacheAdded(FullNodeId),
            CacheRemoved(FullNodeId),
        }
        struct Ledger {
            registered: HashSet<FullNodeId>,
            transitions: Vec<Transition>,
        }
        struct InterfaceLedger(Arc<Mutex<Ledger>>);
        impl AdapterCallback for InterfaceLedger {
            fn register_interfaces(&self, _: &Adapter, id: FullNodeId, interfaces: InterfaceSet) {
                if interfaces.contains(Interface::Accessible) {
                    let mut ledger = self.0.lock().unwrap();
                    assert!(
                        ledger.registered.insert(id),
                        "duplicate Accessible registration: {id:?}"
                    );
                    ledger.transitions.push(Transition::Registered(id));
                }
            }
            fn unregister_interfaces(&self, _: &Adapter, id: FullNodeId, interfaces: InterfaceSet) {
                if interfaces.contains(Interface::Accessible) {
                    let mut ledger = self.0.lock().unwrap();
                    assert!(
                        ledger.registered.remove(&id),
                        "duplicate/unregistered Accessible removal: {id:?}"
                    );
                    ledger.transitions.push(Transition::Unregistered(id));
                }
            }
            fn emit_event(&self, _: &Adapter, event: Event) {
                let transition = match event {
                    Event::Cache(CacheEvent::Added(id)) => Transition::CacheAdded(id),
                    Event::Cache(CacheEvent::Removed(id)) => Transition::CacheRemoved(id),
                    _ => return,
                };
                self.0.lock().unwrap().transitions.push(transition);
            }
        }

        fn viewport(scroll_y: f64) -> Node {
            let children: Vec<NodeId> = (2..40).map(NodeId).collect();
            viewport_with_children(scroll_y, &children)
        }
        fn viewport_with_children(scroll_y: f64, children: &[NodeId]) -> Node {
            let mut node = with_children(Role::ScrollView, children);
            node.set_bounds(Rect::new(0., scroll_y, 240., scroll_y + 480.));
            node.set_transform(Affine::translate((0., -scroll_y)));
            node.set_clips_children();
            node.set_scroll_y(scroll_y);
            node.set_scroll_y_min(0.);
            node.set_scroll_y_max(1000.);
            node
        }
        const INNER_INDEX: u64 = 20;
        const INNER_ID: u64 = INNER_INDEX + 2;
        fn inner_viewport(scroll_y: f64) -> Node {
            let children: Vec<NodeId> = (100..106).map(NodeId).collect();
            let mut node = with_children(Role::ScrollView, &children);
            let row_y = INNER_INDEX as f64 * 34.;
            node.set_bounds(Rect::new(
                0.,
                row_y + scroll_y,
                220.,
                row_y + scroll_y + 30.,
            ));
            node.set_transform(Affine::translate((0., -scroll_y)));
            node.set_clips_children();
            node.set_scroll_y(scroll_y);
            node.set_scroll_y_min(0.);
            node.set_scroll_y_max(180.);
            node
        }
        fn button(index: u64) -> Node {
            let mut button = Node::new(Role::Button);
            let row_y = index as f64 * 34.;
            button.set_bounds(Rect::new(0., row_y, 220., row_y + 30.));
            button
        }
        // A transparent non-clipping node whose child is filtered against
        // the viewport, not against this excluded ancestor.
        fn moving_row(y: f64) -> Node {
            let mut row = with_children(Role::GenericContainer, &[NodeId(40)]);
            row.set_bounds(Rect::new(0., 400., 220., 520.));
            row.set_transform(Affine::translate((0., y)));
            row
        }
        fn moving_child() -> Node {
            let mut child = Node::new(Role::Button);
            child.set_bounds(Rect::new(0., 500., 200., 530.));
            child
        }
        fn reachable(adapter: &Adapter) -> HashSet<FullNodeId> {
            let mut found = HashSet::new();
            let mut stack = vec![adapter.root_id()];
            while let Some(id) = stack.pop() {
                assert!(found.insert(id), "duplicate/cyclic reachable node: {id:?}");
                let children: Vec<FullNodeId> =
                    adapter.platform_node(id).map_children(|id| id).unwrap();
                stack.extend(children);
            }
            found
        }
        fn assert_transition(
            adapter: &mut Adapter,
            ledger: &Arc<Mutex<Ledger>>,
            changes: TreeUpdate,
            expects_movement: bool,
        ) {
            assert_transition_direction(
                adapter,
                ledger,
                changes,
                expects_movement,
                expects_movement,
            );
        }
        fn assert_transition_direction(
            adapter: &mut Adapter,
            ledger: &Arc<Mutex<Ledger>>,
            changes: TreeUpdate,
            expects_add: bool,
            expects_remove: bool,
        ) {
            let before = reachable(adapter);
            {
                let mut old = ledger.lock().unwrap();
                assert_eq!(before, old.registered);
                old.transitions.clear();
            }
            adapter.update(changes);
            let after = reachable(adapter);
            let added: HashSet<_> = after.difference(&before).copied().collect();
            let removed: HashSet<_> = before.difference(&after).copied().collect();
            assert_eq!(
                !added.is_empty(),
                expects_add,
                "fixture added membership mismatch: {added:?}"
            );
            assert_eq!(
                !removed.is_empty(),
                expects_remove,
                "fixture removed membership mismatch: {removed:?}"
            );
            let state = ledger.lock().unwrap();
            assert_eq!(
                after, state.registered,
                "GetChildren and registered Accessible objects disagree"
            );
            assert_eq!(state.transitions.len(), 2 * (added.len() + removed.len()));
            for id in added {
                let register = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::Registered(id))
                    .unwrap();
                let cache = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::CacheAdded(id))
                    .unwrap();
                assert!(
                    register < cache,
                    "registration must precede cache publication"
                );
            }
            for id in removed {
                let unregister = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::Unregistered(id))
                    .unwrap();
                let cache = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::CacheRemoved(id))
                    .unwrap();
                assert!(
                    cache < unregister,
                    "cache removal must precede interface removal"
                );
            }
        }

        let mut nodes = vec![
            (NodeId(0), with_children(Role::Window, &[NodeId(1)])),
            (NodeId(1), viewport(0.)),
        ];
        for index in 0..37u64 {
            let node = if index == INNER_INDEX {
                inner_viewport(0.)
            } else {
                button(index)
            };
            nodes.push((NodeId(index + 2), node));
        }
        nodes.push((NodeId(39), moving_row(0.)));
        nodes.push((NodeId(40), moving_child()));
        for index in 0..6u64 {
            let mut child = Node::new(Role::Button);
            let row_y = INNER_INDEX as f64 * 34. + index as f64 * 34.;
            child.set_bounds(Rect::new(0., row_y, 200., row_y + 30.));
            if index == 5 {
                child.set_hidden();
            }
            nodes.push((NodeId(100 + index), child));
        }
        let initial = TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        };
        let ledger = Arc::new(Mutex::new(Ledger {
            registered: HashSet::new(),
            transitions: Vec::new(),
        }));
        let app_context = AppContext::new(None);
        let mut adapter = Adapter::new(
            &app_context,
            InterfaceLedger(ledger.clone()),
            initial,
            false,
            WindowBounds::default(),
            NoOpActionHandler,
        );
        // Outer viewport-only update: identical ordinary controls, transform changed.
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(1), viewport(480.))]),
            true,
        );
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(1), viewport(480.))]),
            false,
        );
        // The inner viewport is now visible. Its unchanged descendant filter
        // transitions must be reconciled without touching the outer viewport.
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(INNER_ID), inner_viewport(102.))]),
            true,
        );
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(INNER_ID), inner_viewport(0.))]),
            true,
        );
        // Reverse and repeat. A child also changes data in the same update as
        // the parent transform; both normal and derived updates must dedupe.
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(1), viewport(0.))]),
            true,
        );
        let mut changed = button(19);
        changed.set_label("Changed while entering viewport");
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(1), viewport(480.)), (NodeId(21), changed)]),
            true,
        );
        assert_transition(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(1), viewport(0.))]),
            true,
        );
        // A shorter final page can move a non-clipping transparent ancestor
        // while its unchanged child crosses the viewport edge. The ancestor
        // remains ExcludeNode and the child's filtered parent is the viewport.
        let moving_child_id = adapter
            .context
            .read_tree()
            .state()
            .node_by_tree_local_id(NodeId(40), TreeId::ROOT)
            .unwrap()
            .id();
        assert!(!ledger.lock().unwrap().registered.contains(&moving_child_id));
        assert_transition_direction(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(39), moving_row(-50.))]),
            true,
            false,
        );
        assert!(ledger.lock().unwrap().registered.contains(&moving_child_id));
        assert_transition_direction(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(39), moving_row(0.))]),
            false,
            true,
        );
        assert!(!ledger.lock().unwrap().registered.contains(&moving_child_id));
        // A repeated identical update is idempotent; a later re-entry still
        // registers exactly once.
        assert_transition_direction(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(39), moving_row(0.))]),
            false,
            false,
        );
        assert_transition_direction(
            &mut adapter,
            &ledger,
            update(vec![(NodeId(39), moving_row(-50.))]),
            true,
            false,
        );
        assert!(ledger.lock().unwrap().registered.contains(&moving_child_id));
        let hidden = adapter
            .context
            .read_tree()
            .state()
            .node_by_tree_local_id(NodeId(105), TreeId::ROOT)
            .unwrap()
            .id();
        assert!(!ledger.lock().unwrap().registered.contains(&hidden));
    }

    #[test]
    fn clipped_filter_reconciles_unchanged_child_when_sibling_changes() {
        use accesskit::Rect;
        use atspi_common::Interface;
        use std::collections::HashSet;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Transition {
            Registered(FullNodeId),
            Unregistered(FullNodeId),
            CacheAdded(FullNodeId),
            CacheRemoved(FullNodeId),
        }
        struct Ledger {
            registered: HashSet<FullNodeId>,
            transitions: Vec<Transition>,
        }
        struct InterfaceLedger(Arc<Mutex<Ledger>>);
        impl AdapterCallback for InterfaceLedger {
            fn register_interfaces(&self, _: &Adapter, id: FullNodeId, interfaces: InterfaceSet) {
                if interfaces.contains(Interface::Accessible) {
                    let mut ledger = self.0.lock().unwrap();
                    assert!(
                        ledger.registered.insert(id),
                        "duplicate Accessible registration: {id:?}"
                    );
                    ledger.transitions.push(Transition::Registered(id));
                }
            }
            fn unregister_interfaces(&self, _: &Adapter, id: FullNodeId, interfaces: InterfaceSet) {
                if interfaces.contains(Interface::Accessible) {
                    let mut ledger = self.0.lock().unwrap();
                    assert!(
                        ledger.registered.remove(&id),
                        "duplicate Accessible removal: {id:?}"
                    );
                    ledger.transitions.push(Transition::Unregistered(id));
                }
            }
            fn emit_event(&self, _: &Adapter, event: Event) {
                let transition = match event {
                    Event::Cache(CacheEvent::Added(id)) => Transition::CacheAdded(id),
                    Event::Cache(CacheEvent::Removed(id)) => Transition::CacheRemoved(id),
                    _ => return,
                };
                self.0.lock().unwrap().transitions.push(transition);
            }
        }
        fn viewport(children: &[NodeId]) -> Node {
            let mut node = with_children(Role::ScrollView, children);
            node.set_bounds(Rect::new(0., 0., 240., 480.));
            node.set_clips_children();
            node.set_scroll_y(0.);
            node.set_scroll_y_min(0.);
            node.set_scroll_y_max(500.);
            node
        }
        fn transparent_parent() -> Node {
            let mut node = with_children(Role::GenericContainer, &[NodeId(3)]);
            node.set_bounds(Rect::new(0., 400., 220., 540.));
            node
        }
        fn target_child() -> Node {
            let mut node = Node::new(Role::Button);
            node.set_bounds(Rect::new(0., 500., 200., 530.));
            node
        }
        fn visible_sibling() -> Node {
            let mut node = Node::new(Role::Button);
            node.set_bounds(Rect::new(0., 450., 200., 480.));
            node
        }
        fn reachable(adapter: &Adapter) -> HashSet<FullNodeId> {
            let mut found = HashSet::new();
            let mut stack = vec![adapter.root_id()];
            while let Some(id) = stack.pop() {
                assert!(found.insert(id), "duplicate/cyclic reachable node: {id:?}");
                let children: Vec<FullNodeId> = adapter
                    .platform_node(id)
                    .map_children(|child| child)
                    .unwrap();
                stack.extend(children);
            }
            found
        }
        fn apply_and_assert(
            adapter: &mut Adapter,
            ledger: &Arc<Mutex<Ledger>>,
            update: TreeUpdate,
            expected_added_count: usize,
            expected_removed_count: usize,
            target: FullNodeId,
            target_visible: bool,
        ) {
            let before = reachable(adapter);
            assert_eq!(before, ledger.lock().unwrap().registered);
            ledger.lock().unwrap().transitions.clear();
            adapter.update(update);
            let after = reachable(adapter);
            let added: HashSet<_> = after.difference(&before).copied().collect();
            let removed: HashSet<_> = before.difference(&after).copied().collect();
            assert_eq!(added.len(), expected_added_count);
            assert_eq!(removed.len(), expected_removed_count);
            assert_eq!(after.contains(&target), target_visible);
            let state = ledger.lock().unwrap();
            assert_eq!(
                after, state.registered,
                "GetChildren and registered Accessible objects disagree"
            );
            assert_eq!(state.transitions.len(), 2 * (added.len() + removed.len()));
            for id in added {
                let register = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::Registered(id))
                    .unwrap();
                let cache = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::CacheAdded(id))
                    .unwrap();
                assert!(
                    register < cache,
                    "registration must precede cache publication"
                );
            }
            for id in removed {
                let unregister = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::Unregistered(id))
                    .unwrap();
                let cache = state
                    .transitions
                    .iter()
                    .position(|t| *t == Transition::CacheRemoved(id))
                    .unwrap();
                assert!(
                    cache < unregister,
                    "cache removal must precede interface removal"
                );
            }
        }

        let initial = TreeUpdate {
            nodes: vec![
                (NodeId(0), with_children(Role::Window, &[NodeId(1)])),
                (NodeId(1), viewport(&[NodeId(2)])),
                (NodeId(2), transparent_parent()),
                (NodeId(3), target_child()),
            ],
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        };
        let ledger = Arc::new(Mutex::new(Ledger {
            registered: HashSet::new(),
            transitions: Vec::new(),
        }));
        let app_context = AppContext::new(None);
        let mut adapter = Adapter::new(
            &app_context,
            InterfaceLedger(ledger.clone()),
            initial,
            false,
            WindowBounds::default(),
            NoOpActionHandler,
        );
        let target = adapter
            .context
            .read_tree()
            .state()
            .node_by_tree_local_id(NodeId(3), TreeId::ROOT)
            .unwrap()
            .id();
        assert!(
            adapter
                .context
                .read_tree()
                .state()
                .node_by_tree_local_id(NodeId(4), TreeId::ROOT)
                .is_none()
        );
        assert!(!reachable(&adapter).contains(&target));
        assert!(!ledger.lock().unwrap().registered.contains(&target));

        // Inserting an intersecting filtered sibling immediately before the
        // transparent parent makes the unchanged child adjacent in the
        // filtered sibling order. Viewport geometry and target data do not
        // change; only the parent's children list and the new sibling do.
        apply_and_assert(
            &mut adapter,
            &ledger,
            update(vec![
                (NodeId(1), viewport(&[NodeId(4), NodeId(2)])),
                (NodeId(4), visible_sibling()),
            ]),
            2,
            0,
            target,
            true,
        );
        assert!(ledger.lock().unwrap().registered.contains(&target));
        let sibling_id = adapter
            .context
            .read_tree()
            .state()
            .node_by_tree_local_id(NodeId(4), TreeId::ROOT)
            .unwrap()
            .id();

        // An identical update produces no duplicate cache or interface events.
        let same = update(vec![
            (NodeId(1), viewport(&[NodeId(4), NodeId(2)])),
            (NodeId(4), visible_sibling()),
        ]);
        apply_and_assert(&mut adapter, &ledger, same, 0, 0, target, true);
        assert!(ledger.lock().unwrap().registered.contains(&sibling_id));
    }

    #[test]
    fn no_cache_events_on_construction() {
        let (_adapter, ops) = build(initial_tree());
        assert!(ops.lock().unwrap().is_empty());
    }

    #[test]
    fn add_node_emits_one_added() {
        let (mut adapter, ops) = build(initial_tree());
        ops.lock().unwrap().clear();
        adapter.update(update(vec![
            (
                NodeId(0),
                with_children(Role::Window, &[NodeId(1), NodeId(2)]),
            ),
            (NodeId(2), Node::new(Role::Button)),
        ]));
        let ops = ops.lock().unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], CacheOp::Added(_)));
    }

    #[test]
    fn remove_node_emits_removed_for_same_id() {
        let (mut adapter, ops) = build(initial_tree());
        adapter.update(update(vec![
            (
                NodeId(0),
                with_children(Role::Window, &[NodeId(1), NodeId(2)]),
            ),
            (NodeId(2), Node::new(Role::Button)),
        ]));
        let added_id = match ops.lock().unwrap().as_slice() {
            [CacheOp::Added(id)] => *id,
            other => panic!("expected exactly one Added, got {other:?}"),
        };
        ops.lock().unwrap().clear();
        adapter.update(update(vec![(
            NodeId(0),
            with_children(Role::Window, &[NodeId(1)]),
        )]));
        assert_eq!(*ops.lock().unwrap(), vec![CacheOp::Removed(added_id)]);
    }

    #[test]
    fn subtree_add_emits_added_per_node() {
        let (mut adapter, ops) = build(initial_tree());
        ops.lock().unwrap().clear();
        adapter.update(update(vec![
            (
                NodeId(0),
                with_children(Role::Window, &[NodeId(1), NodeId(2)]),
            ),
            (
                NodeId(2),
                with_children(Role::Group, &[NodeId(3), NodeId(4)]),
            ),
            (NodeId(3), Node::new(Role::Button)),
            (NodeId(4), Node::new(Role::Button)),
        ]));
        let ops = ops.lock().unwrap();
        assert_eq!(ops.len(), 3);
        assert!(ops.iter().all(|op| matches!(op, CacheOp::Added(_))));
    }

    #[test]
    fn subtree_remove_emits_removed_per_node() {
        let (mut adapter, ops) = build(initial_tree());
        adapter.update(update(vec![
            (
                NodeId(0),
                with_children(Role::Window, &[NodeId(1), NodeId(2)]),
            ),
            (
                NodeId(2),
                with_children(Role::Group, &[NodeId(3), NodeId(4)]),
            ),
            (NodeId(3), Node::new(Role::Button)),
            (NodeId(4), Node::new(Role::Button)),
        ]));
        ops.lock().unwrap().clear();
        adapter.update(update(vec![(
            NodeId(0),
            with_children(Role::Window, &[NodeId(1)]),
        )]));
        let ops = ops.lock().unwrap();
        assert_eq!(ops.len(), 3);
        assert!(ops.iter().all(|op| matches!(op, CacheOp::Removed(_))));
    }

    #[test]
    fn filter_transition_into_tree_emits_added() {
        let mut hidden = Node::new(Role::Button);
        hidden.set_hidden();
        let (mut adapter, ops) = build(TreeUpdate {
            nodes: vec![
                (
                    NodeId(0),
                    with_children(Role::Window, &[NodeId(1), NodeId(2)]),
                ),
                (NodeId(1), Node::new(Role::Button)),
                (NodeId(2), hidden),
            ],
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        });
        ops.lock().unwrap().clear();
        adapter.update(update(vec![(NodeId(2), Node::new(Role::Button))]));
        let ops = ops.lock().unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], CacheOp::Added(_)));
    }

    #[test]
    fn filter_transition_out_of_tree_emits_removed() {
        let (mut adapter, ops) = build(initial_tree());
        ops.lock().unwrap().clear();
        let mut hidden = Node::new(Role::Button);
        hidden.set_hidden();
        adapter.update(update(vec![(NodeId(1), hidden)]));
        let ops = ops.lock().unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], CacheOp::Removed(_)));
    }
}
