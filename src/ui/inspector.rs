//! The inspector panel: a reflection-driven, read-only view of the selected entity's components.
//!
//! Editable fields are the next step; see the roadmap in the README.

use std::any::TypeId;

use bevy::feathers::display::{label, label_dim};
use bevy::prelude::*;

use crate::scene::EditorEntity;
use crate::selection::Selection;

/// The container the inspector content is spawned into.
#[derive(Component, Default, Clone)]
pub struct InspectorBody;

/// Marks content spawned by the inspector, so it can be cleared.
#[derive(Component)]
struct InspectorContent;

/// One component of the inspected entity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedComponent {
    /// Short type name, e.g. `Transform`.
    pub name: String,
    /// Human-readable value, or `None` for derived or unreflectable components.
    pub value: Option<String>,
}

/// Components the engine derives from others. Listed by name only to keep the panel readable.
fn is_derived(type_id: TypeId) -> bool {
    [
        TypeId::of::<GlobalTransform>(),
        TypeId::of::<InheritedVisibility>(),
        TypeId::of::<ViewVisibility>(),
        TypeId::of::<Mesh3d>(),
        TypeId::of::<MeshMaterial3d<StandardMaterial>>(),
        TypeId::of::<EditorEntity>(),
        TypeId::of::<Children>(),
        TypeId::of::<bevy::camera::primitives::Aabb>(),
        TypeId::of::<bevy::picking::hover::PickingInteraction>(),
        TypeId::of::<bevy::camera::visibility::VisibilityClass>(),
        TypeId::of::<bevy::transform::components::TransformTreeChanged>(),
    ]
    .contains(&type_id)
}

fn format_value(type_id: TypeId, value: &dyn PartialReflect) -> String {
    if type_id == TypeId::of::<Transform>()
        && let Some(t) = value.try_downcast_ref::<Transform>()
    {
        let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ);
        let deg = Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI);
        return format!(
            "translation  {:.2}  {:.2}  {:.2}\nrotation     {:.1}°  {:.1}°  {:.1}°\nscale        {:.2}  {:.2}  {:.2}",
            t.translation.x,
            t.translation.y,
            t.translation.z,
            deg.x,
            deg.y,
            deg.z,
            t.scale.x,
            t.scale.y,
            t.scale.z,
        );
    }
    if let Some(name) = value.try_downcast_ref::<Name>() {
        return name.as_str().to_string();
    }
    format!("{value:#?}")
}

/// Lists the components of `entity`: authoring components first, with their values.
pub fn inspect(world: &World, entity: Entity) -> Vec<InspectedComponent> {
    let Ok(entity_ref) = world.get_entity(entity) else {
        return Vec::new();
    };
    let registry = world.resource::<AppTypeRegistry>().read();
    let mut shown = Vec::new();
    let mut derived = Vec::new();
    let mut internal = 0;
    for info in entity_ref
        .archetype()
        .components()
        .iter()
        .filter_map(|&id| world.components().get_info(id))
    {
        let Some(type_id) = info.type_id() else {
            internal += 1;
            continue;
        };
        let Some(registration) = registry.get(type_id) else {
            internal += 1;
            continue;
        };
        let name = registration
            .type_info()
            .type_path_table()
            .short_path()
            .to_string();
        if is_derived(type_id) {
            derived.push(name);
            continue;
        }
        let value = registration
            .data::<ReflectComponent>()
            .and_then(|reflect| reflect.reflect(entity_ref))
            .map(|value| format_value(type_id, value.as_partial_reflect()));
        shown.push(InspectedComponent { name, value });
    }
    shown.sort_by(|a, b| a.name.cmp(&b.name));
    // Name and Transform are what you look for first.
    for first in ["Transform", "Name"] {
        if let Some(i) = shown.iter().position(|c| c.name == first) {
            let c = shown.remove(i);
            shown.insert(0, c);
        }
    }
    if !derived.is_empty() || internal > 0 {
        derived.sort();
        let mut summary = derived.join(", ");
        if internal > 0 {
            if !summary.is_empty() {
                summary.push_str(", ");
            }
            summary.push_str(&format!("{internal} unreflected"));
        }
        shown.push(InspectedComponent {
            name: "Derived".to_string(),
            value: Some(summary),
        });
    }
    shown
}

pub(super) fn rebuild_inspector(
    world: &mut World,
    mut last: Local<Option<(Option<Entity>, Vec<InspectedComponent>)>>,
) {
    let selected = world.resource::<Selection>().0;
    let components = selected.map(|e| inspect(world, e)).unwrap_or_default();
    let state = (selected, components);
    if last.as_ref() == Some(&state) {
        return;
    }

    let Ok(body) = world
        .query_filtered::<Entity, With<InspectorBody>>()
        .single(world)
    else {
        return;
    };
    let old: Vec<Entity> = world
        .query_filtered::<Entity, With<InspectorContent>>()
        .iter(world)
        .collect();
    let mut commands = world.commands();
    for entity in old {
        commands.entity(entity).despawn();
    }

    if state.0.is_none() {
        commands
            .spawn_scene(label_dim("Nothing selected"))
            .insert((InspectorContent, ChildOf(body)));
    }
    for component in &state.1 {
        commands.spawn_scene(label(component.name.clone())).insert((
            InspectorContent,
            ChildOf(body),
            Node {
                margin: UiRect::top(px(6)),
                ..default()
            },
        ));
        if let Some(value) = &component.value {
            commands.spawn_scene(label_dim(value.clone())).insert((
                InspectorContent,
                ChildOf(body),
                Node {
                    margin: UiRect::left(px(8)),
                    ..default()
                },
            ));
        }
    }
    world.flush();
    *last = Some(state);
}
