//! Headless tests for the parts of the editor that don't need a window or GPU.

use bevy::prelude::*;
use murder::actions::{EditorAction, run_action};
use murder::io;
use murder::scene::{EditorEntity, Primitive, PrimitiveShape, ScenePlugin, primitive_bundle};
use murder::selection::{Selection, SelectionPlugin};

/// A minimal app with the editor's scene model but no rendering.
fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .register_type::<PointLight>()
        .register_type::<DirectionalLight>()
        .init_resource::<murder::actions::StatusMessage>()
        .add_plugins((ScenePlugin, SelectionPlugin, murder::history::HistoryPlugin));
    app.update();
    app
}

fn scene_names(world: &mut World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query_filtered::<&Name, With<EditorEntity>>()
        .iter(world)
        .map(|n| n.as_str().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn default_scene_round_trips_through_ron() {
    let mut app = headless_app();
    let world = app.world_mut();
    let before = scene_names(world);
    assert_eq!(before, ["Cube", "Ground", "Sphere", "Sun"]);

    let ron = io::serialize_scene(world).expect("serialize");
    assert!(ron.contains("Primitive"), "{ron}");
    assert!(
        !ron.contains("Mesh3d"),
        "runtime components must not be saved:\n{ron}"
    );

    let loaded = io::deserialize_scene(world, &ron).expect("deserialize");
    assert_eq!(loaded, 4);
    assert_eq!(scene_names(world), before);

    // Hierarchy survives: the sphere is still the cube's child, at the same local offset.
    let (sphere_parent, sphere_transform) = world
        .query::<(&Name, &ChildOf, &Transform)>()
        .iter(world)
        .find(|(name, ..)| name.as_str() == "Sphere")
        .map(|(_, parent, transform)| (parent.parent(), *transform))
        .expect("sphere has a parent");
    assert_eq!(world.get::<Name>(sphere_parent).unwrap().as_str(), "Cube");
    assert_eq!(sphere_transform.translation, Vec3::Y);

    // Meshes are rebuilt from the authoring component after loading.
    app.update();
    let world = app.world_mut();
    let primitives = world
        .query_filtered::<&Primitive, With<Mesh3d>>()
        .iter(world)
        .count();
    assert_eq!(primitives, 3);
}

#[test]
fn actions_spawn_select_nudge_and_delete() {
    let mut app = headless_app();
    let world = app.world_mut();

    run_action(
        world,
        &EditorAction::SpawnPrimitive(PrimitiveShape::Cylinder),
    );
    let spawned = world
        .resource::<Selection>()
        .0
        .expect("new entity is selected");
    assert_eq!(world.get::<Name>(spawned).unwrap().as_str(), "Cylinder");

    run_action(world, &EditorAction::NudgeSelected(Vec3::X));
    assert_eq!(
        world.get::<Transform>(spawned).unwrap().translation,
        Vec3::new(1.0, 0.5, 0.0)
    );

    run_action(world, &EditorAction::DeleteSelected);
    assert!(is_deleted(world, spawned));
    assert_eq!(world.resource::<Selection>().0, None);
}

#[test]
fn deleting_a_parent_removes_its_children() {
    let mut app = headless_app();
    let world = app.world_mut();
    let parent = world
        .spawn(primitive_bundle(PrimitiveShape::Cube, Transform::default()))
        .id();
    let child = world
        .spawn((
            primitive_bundle(PrimitiveShape::Sphere, Transform::default()),
            ChildOf(parent),
        ))
        .id();
    world.resource_mut::<Selection>().0 = Some(parent);
    run_action(world, &EditorAction::DeleteSelected);
    assert!(is_deleted(world, child));
}

/// Deleted entities are soft-deleted (see `murder::history`): gone from every default query.
fn is_deleted(world: &mut World, entity: Entity) -> bool {
    world.query::<Entity>().iter(world).all(|e| e != entity)
}

#[test]
fn loading_after_deleting_restores_children() {
    let mut app = headless_app();
    let world = app.world_mut();
    let ron = io::serialize_scene(world).expect("serialize");

    let cube = world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, n)| n.as_str() == "Cube")
        .unwrap()
        .0;
    world.resource_mut::<Selection>().0 = Some(cube);
    run_action(world, &EditorAction::DeleteSelected);
    assert_eq!(scene_names(world), ["Ground", "Sun"]);

    io::deserialize_scene(world, &ron).expect("deserialize");
    assert_eq!(scene_names(world), ["Cube", "Ground", "Sphere", "Sun"]);
    let (cube, children) = world
        .query::<(Entity, &Name, &Children)>()
        .iter(world)
        .find(|(_, n, _)| n.as_str() == "Cube")
        .map(|(e, _, c)| (e, c.to_vec()))
        .expect("cube has children");
    assert_eq!(children.len(), 1);
    assert_eq!(world.get::<ChildOf>(children[0]).unwrap().parent(), cube);
}
