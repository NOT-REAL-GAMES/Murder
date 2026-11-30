//! Editor actions: the single entry point for anything that changes the edited scene.
//!
//! UI buttons and keyboard shortcuts both trigger an [`EditorAction`]. Keeping
//! every mutation behind one event gives undo/redo, scripting and a command
//! palette a single place to hook in later.

use bevy::input::ButtonInput;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::EditableText;

use crate::fields::{FieldRef, FieldValue};
use crate::history::{self, Change};
use crate::io;
use crate::scene::{self, EditorEntity, PrimitiveShape};
use crate::selection::Selection;

/// Something the user asked the editor to do.
#[derive(Event, Clone, Debug, PartialEq)]
pub enum EditorAction {
    SpawnPrimitive(PrimitiveShape),
    SpawnPointLight,
    DeleteSelected,
    Deselect,
    /// Moves the selection by this offset in world space.
    NudgeSelected(Vec3),
    /// Sets one field of a component, e.g. from the inspector.
    SetField(FieldRef, FieldValue),
    Undo,
    Redo,
    Save,
    Load,
}

/// A one-line message shown in the status bar.
#[derive(Resource, Default, Debug, Clone)]
pub struct StatusMessage(pub String);

pub struct ActionsPlugin;

impl Plugin for ActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StatusMessage>()
            .add_observer(apply_action)
            .add_systems(Update, keyboard_shortcuts);
    }
}

fn apply_action(action: On<EditorAction>, mut commands: Commands) {
    let action = action.event().clone();
    // Exclusive access keeps actions simple to write and makes ordering obvious.
    commands.queue(move |world: &mut World| run_action(world, &action));
}

/// Applies an action directly to a world. Public so tests and future scripting can drive the editor.
pub fn run_action(world: &mut World, action: &EditorAction) {
    let selected = world.resource::<Selection>().0;
    let status = match action {
        EditorAction::SpawnPrimitive(shape) => {
            let entity = world
                .spawn(scene::primitive_bundle(
                    *shape,
                    Transform::from_xyz(0.0, 0.5, 0.0),
                ))
                .id();
            world.resource_mut::<Selection>().0 = Some(entity);
            let label = format!("Added {}", shape.label());
            history::record(world, label.clone(), Change::Spawn(entity));
            label
        }
        EditorAction::SpawnPointLight => {
            let entity = world
                .spawn(scene::point_light_bundle(Transform::from_xyz(
                    0.0, 3.0, 0.0,
                )))
                .id();
            world.resource_mut::<Selection>().0 = Some(entity);
            let label = "Added point light".to_string();
            history::record(world, label.clone(), Change::Spawn(entity));
            label
        }
        EditorAction::DeleteSelected => match selected {
            Some(entity) if world.get::<EditorEntity>(entity).is_some() => {
                let label = format!("Deleted {}", display_name(world, entity));
                // Soft delete, so undo can bring it back. See `history`.
                history::set_enabled(world, entity, false);
                world.resource_mut::<Selection>().0 = None;
                history::record(world, label.clone(), Change::Delete(entity));
                label
            }
            _ => "Nothing selected".to_string(),
        },
        EditorAction::Deselect => {
            world.resource_mut::<Selection>().0 = None;
            return;
        }
        EditorAction::NudgeSelected(offset) => {
            let Some(entity) = selected else { return };
            let Some(mut transform) = world.get_mut::<Transform>(entity) else {
                return;
            };
            let old = transform.translation;
            transform.translation += *offset;
            let new = transform.translation;
            let label = format!("Moved {}", display_name(world, entity));
            history::record(world, label, Change::Move { entity, old, new });
            return;
        }
        EditorAction::SetField(field, value) => {
            if let Some(old) = field.write(world, *value)
                && old != *value
            {
                let label = format!("Edited {}", display_name(world, field.entity));
                history::record(
                    world,
                    label,
                    Change::Field {
                        field: field.clone(),
                        old,
                        new: *value,
                    },
                );
            }
            return;
        }
        EditorAction::Undo => match history::undo(world) {
            Some(label) => format!("Undid: {label}"),
            None => "Nothing to undo".to_string(),
        },
        EditorAction::Redo => match history::redo(world) {
            Some(label) => format!("Redid: {label}"),
            None => "Nothing to redo".to_string(),
        },
        EditorAction::Save => match io::save_scene(world, io::DEFAULT_SCENE_PATH) {
            Ok(count) => format!("Saved {count} entities to {}", io::DEFAULT_SCENE_PATH),
            Err(err) => format!("Save failed: {err}"),
        },
        EditorAction::Load => match io::load_scene(world, io::DEFAULT_SCENE_PATH) {
            Ok(count) => {
                // Entity ids from before the load are gone, so history can't refer to them.
                history::clear(world);
                world.resource_mut::<Selection>().0 = None;
                format!("Loaded {count} entities from {}", io::DEFAULT_SCENE_PATH)
            }
            Err(err) => format!("Load failed: {err}"),
        },
    };
    info!("{status}");
    world.resource_mut::<StatusMessage>().0 = status;
}

/// The name shown for an entity in the hierarchy and status bar.
pub fn display_name(world: &World, entity: Entity) -> String {
    world
        .get::<Name>(entity)
        .map(|name| name.as_str().to_string())
        .unwrap_or_else(|| format!("Entity {entity}"))
}

fn keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    focus: Res<InputFocus>,
    text_fields: Query<(), With<EditableText>>,
    mut commands: Commands,
) {
    // Keys belong to the text field while typing in one. (Buttons take focus
    // too when clicked, so only text fields count.)
    if focus.get().is_some_and(|e| text_fields.contains(e)) {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    // While flying the camera (right mouse held) WASD and friends belong to the camera.
    if mouse.pressed(MouseButton::Right) {
        return;
    }

    let mut trigger = |action| commands.trigger(action);
    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        trigger(EditorAction::Save);
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        trigger(if shift {
            EditorAction::Redo
        } else {
            EditorAction::Undo
        });
    }
    if ctrl && keys.just_pressed(KeyCode::KeyY) {
        trigger(EditorAction::Redo);
    }
    if ctrl && keys.just_pressed(KeyCode::KeyO) {
        trigger(EditorAction::Load);
    }
    if keys.just_pressed(KeyCode::Delete) {
        trigger(EditorAction::DeleteSelected);
    }
    if keys.just_pressed(KeyCode::Escape) {
        trigger(EditorAction::Deselect);
    }

    let step = if keys.pressed(KeyCode::ShiftLeft) {
        1.0
    } else {
        0.1
    };
    let nudges = [
        (KeyCode::ArrowLeft, Vec3::NEG_X),
        (KeyCode::ArrowRight, Vec3::X),
        (KeyCode::ArrowUp, if ctrl { Vec3::Y } else { Vec3::NEG_Z }),
        (KeyCode::ArrowDown, if ctrl { Vec3::NEG_Y } else { Vec3::Z }),
    ];
    for (key, dir) in nudges {
        if keys.just_pressed(key) {
            trigger(EditorAction::NudgeSelected(dir * step));
        }
    }
}
