//! Saving and loading the edited scene as `.scn.ron`.
//!
//! Only an allowlist of authoring components is written, so editor-internal
//! and runtime-derived state (meshes, materials, UI) never leaks into a scene file.

use std::any::TypeId;
use std::path::Path;

use bevy::asset::{AssetPath, LoadFromPath, UntypedHandle};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::*;
use bevy::world_serialization::serde::WorldDeserializer;
use bevy::world_serialization::{DynamicWorld, DynamicWorldBuilder};
use serde::de::DeserializeSeed;

use crate::scene::{EditorEntity, Primitive};

pub const DEFAULT_SCENE_PATH: &str = "assets/scenes/untitled.scn.ron";

/// Serializes every [`EditorEntity`] to RON.
pub fn serialize_scene(world: &World) -> Result<String, String> {
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    let entities: Vec<Entity> = world.iter_entities_with::<EditorEntity>().collect();
    let dynamic = DynamicWorldBuilder::from_world(world, &registry)
        .deny_all()
        .allow_component::<EditorEntity>()
        .allow_component::<Name>()
        .allow_component::<Transform>()
        // Both sides of the hierarchy are saved: loading inserts relationships
        // without running their hooks, so `Children` isn't rebuilt from `ChildOf`.
        .allow_component::<ChildOf>()
        .allow_component::<Children>()
        .allow_component::<Primitive>()
        .allow_component::<PointLight>()
        .allow_component::<DirectionalLight>()
        .extract_entities(entities.into_iter())
        .build();
    dynamic.serialize(&registry).map_err(|e| e.to_string())
}

/// Replaces the edited scene with the one described by `ron`. Returns the number of entities loaded.
pub fn deserialize_scene(world: &mut World, ron: &str) -> Result<usize, String> {
    let dynamic = {
        let registry = world.resource::<AppTypeRegistry>().clone();
        let registry = registry.read();
        let mut deserializer = ron::de::Deserializer::from_str(ron).map_err(|e| e.to_string())?;
        let seed = WorldDeserializer {
            type_registry: &registry,
            load_from_path: &mut NoExternalAssets,
        };
        let dynamic: DynamicWorld = seed
            .deserialize(&mut deserializer)
            .map_err(|e| deserializer.span_error(e).to_string())?;
        dynamic
    };

    clear_scene(world);
    let mut entity_map = EntityHashMap::default();
    dynamic
        .write_to_world(world, &mut entity_map)
        .map_err(|e| e.to_string())?;
    Ok(entity_map.len())
}

/// Despawns every entity in the edited scene.
pub fn clear_scene(world: &mut World) {
    // Includes soft-deleted entities (see `history`), which a load makes unreachable.
    let entities: Vec<Entity> = world.iter_all_entities_with::<EditorEntity>().collect();
    for entity in entities {
        // A parent may already have taken its children with it.
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
}

pub fn save_scene(world: &World, path: impl AsRef<Path>) -> Result<usize, String> {
    let path = path.as_ref();
    let ron = serialize_scene(world)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, ron).map_err(|e| e.to_string())?;
    Ok(world.iter_entities_with::<EditorEntity>().count())
}

pub fn load_scene(world: &mut World, path: impl AsRef<Path>) -> Result<usize, String> {
    let ron = std::fs::read_to_string(path.as_ref()).map_err(|e| e.to_string())?;
    deserialize_scene(world, &ron)
}

/// Scene files written by Murder don't reference external assets yet, so any
/// handle found while loading is a bug or a hand-edited file.
struct NoExternalAssets;

impl LoadFromPath for NoExternalAssets {
    fn load_from_path_erased(
        &mut self,
        _type_id: TypeId,
        path: AssetPath<'static>,
    ) -> UntypedHandle {
        panic!("Murder scenes can't reference external assets yet (found {path})");
    }
}

/// Small helpers so callers don't have to build a query state.
trait IterEntitiesWith {
    /// Entities with `C`, skipping soft-deleted ([`Disabled`]) ones.
    fn iter_entities_with<C: Component>(&self) -> impl Iterator<Item = Entity>;
    /// Entities with `C`, including soft-deleted ones.
    fn iter_all_entities_with<C: Component>(&self) -> impl Iterator<Item = Entity>;
}

impl IterEntitiesWith for World {
    fn iter_entities_with<C: Component>(&self) -> impl Iterator<Item = Entity> {
        let disabled = self.component_id::<Disabled>();
        self.iter_all_entities_with::<C>()
            .filter(move |&e| disabled.is_none_or(|id| !self.entity(e).contains_id(id)))
    }

    fn iter_all_entities_with<C: Component>(&self) -> impl Iterator<Item = Entity> {
        let id = self.component_id::<C>();
        self.archetypes()
            .iter()
            .filter(move |archetype| id.is_some_and(|id| archetype.contains(id)))
            .flat_map(|archetype| archetype.entities().iter().map(|e| e.id()))
    }
}
