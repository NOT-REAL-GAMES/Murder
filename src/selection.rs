//! What the user has selected.

use bevy::prelude::*;

use crate::scene::EditorEntity;

/// The currently selected scene entity, if any.
///
/// Single selection for now; multi-selection is on the roadmap.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection(pub Option<Entity>);

pub struct SelectionPlugin;

impl Plugin for SelectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>()
            .add_systems(PostUpdate, clear_dangling_selection);
    }
}

/// Drops the selection when the selected entity is gone.
fn clear_dangling_selection(
    mut selection: ResMut<Selection>,
    entities: Query<(), With<EditorEntity>>,
) {
    if let Some(entity) = selection.0
        && !entities.contains(entity)
    {
        selection.0 = None;
    }
}
