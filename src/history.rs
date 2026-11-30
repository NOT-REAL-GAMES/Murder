//! Undo/redo.
//!
//! Every [`EditorAction`](crate::actions::EditorAction) that changes the scene
//! records a [`Change`] that knows how to revert and re-apply itself.
//!
//! Deleting doesn't despawn: the entity and its descendants get Bevy's
//! [`Disabled`] marker, which hides them from every default query (rendering,
//! picking, the hierarchy, saving). Undo just removes the marker, so entity
//! ids stay stable and older history entries keep pointing at the right
//! entities. Disabled entities are despawned for real once no history entry
//! can bring them back.

use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::*;

use crate::fields::{FieldRef, FieldValue};

/// Oldest entries are dropped past this many.
pub const MAX_HISTORY: usize = 200;

/// A reversible change to the edited scene.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// An entity (with its descendants) was added.
    Spawn(Entity),
    /// An entity (with its descendants) was removed.
    Delete(Entity),
    /// A component field changed from `old` to `new`.
    Field {
        field: FieldRef,
        old: FieldValue,
        new: FieldValue,
    },
    /// An entity was moved from `old` to `new` (local translation).
    Move {
        entity: Entity,
        old: Vec3,
        new: Vec3,
    },
}

/// One undo step: a label for the status bar and the change itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub change: Change,
}

#[derive(Resource, Default, Debug)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
}

pub struct HistoryPlugin;

impl Plugin for HistoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<History>();
    }
}

/// Records a change that has already been applied to the world.
///
/// Consecutive edits of the same field (dragging a number, typing) and
/// consecutive moves of the same entity (nudging) merge into one entry.
pub fn record(world: &mut World, label: impl Into<String>, change: Change) {
    let mut history = world.resource_mut::<History>();
    let dropped_redo = std::mem::take(&mut history.redo);

    let merged = match (history.undo.last_mut(), &change) {
        (
            Some(Entry {
                change: Change::Field { field, new, .. },
                ..
            }),
            Change::Field {
                field: next,
                new: next_new,
                ..
            },
        ) if field == next && dropped_redo.is_empty() => {
            *new = *next_new;
            true
        }
        (
            Some(Entry {
                change: Change::Move { entity, new, .. },
                ..
            }),
            Change::Move {
                entity: next,
                new: next_new,
                ..
            },
        ) if entity == next && dropped_redo.is_empty() => {
            *new = *next_new;
            true
        }
        _ => false,
    };
    if !merged {
        history.undo.push(Entry {
            label: label.into(),
            change,
        });
    }
    let overflow: Vec<Entry> = if history.undo.len() > MAX_HISTORY {
        let excess = history.undo.len() - MAX_HISTORY;
        history.undo.drain(..excess).collect()
    } else {
        Vec::new()
    };

    // A redone spawn can never come back once its redo entry is gone, and an
    // old delete can never be undone once it falls off the end.
    for entry in dropped_redo {
        if let Change::Spawn(entity) = entry.change {
            purge(world, entity);
        }
    }
    for entry in overflow {
        if let Change::Delete(entity) = entry.change {
            purge(world, entity);
        }
    }
}

/// Reverts the most recent change. Returns its label.
pub fn undo(world: &mut World) -> Option<String> {
    let entry = world.resource_mut::<History>().undo.pop()?;
    match &entry.change {
        Change::Spawn(entity) => set_enabled(world, *entity, false),
        Change::Delete(entity) => set_enabled(world, *entity, true),
        Change::Field { field, old, .. } => {
            field.write(world, *old);
        }
        Change::Move { entity, old, .. } => set_translation(world, *entity, *old),
    }
    let label = entry.label.clone();
    world.resource_mut::<History>().redo.push(entry);
    Some(label)
}

/// Re-applies the most recently undone change. Returns its label.
pub fn redo(world: &mut World) -> Option<String> {
    let entry = world.resource_mut::<History>().redo.pop()?;
    match &entry.change {
        Change::Spawn(entity) => set_enabled(world, *entity, true),
        Change::Delete(entity) => set_enabled(world, *entity, false),
        Change::Field { field, new, .. } => {
            field.write(world, *new);
        }
        Change::Move { entity, new, .. } => set_translation(world, *entity, *new),
    }
    let label = entry.label.clone();
    world.resource_mut::<History>().undo.push(entry);
    Some(label)
}

/// Forgets all history, e.g. after loading a scene. Deleted entities are despawned.
pub fn clear(world: &mut World) {
    let mut history = world.resource_mut::<History>();
    history.undo.clear();
    history.redo.clear();
    let disabled: Vec<Entity> = world
        .query_filtered::<Entity, (With<Disabled>, With<crate::scene::EditorEntity>)>()
        .iter(world)
        .collect();
    for entity in disabled {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
}

/// Soft-deletes (or restores) an entity and all of its descendants.
pub fn set_enabled(world: &mut World, root: Entity, enabled: bool) {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Ok(mut entity_mut) = world.get_entity_mut(entity) else {
            continue;
        };
        if let Some(children) = entity_mut.get::<Children>() {
            stack.extend(children.iter());
        }
        if enabled {
            entity_mut.remove::<Disabled>();
        } else {
            entity_mut.insert(Disabled);
        }
    }
}

fn purge(world: &mut World, entity: Entity) {
    if world.get::<Disabled>(entity).is_some()
        && let Ok(entity) = world.get_entity_mut(entity)
    {
        entity.despawn();
    }
}

fn set_translation(world: &mut World, entity: Entity, translation: Vec3) {
    if let Some(mut transform) = world.get_mut::<Transform>(entity) {
        transform.translation = translation;
    }
}
