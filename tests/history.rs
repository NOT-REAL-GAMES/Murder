//! Undo/redo, without a window.

use std::any::TypeId;

use bevy::prelude::*;
use murder::actions::{EditorAction, StatusMessage, run_action};
use murder::fields::{FieldKind, FieldRef, FieldValue};
use murder::history::{History, HistoryPlugin};
use murder::io;
use murder::scene::{EditorEntity, PrimitiveShape, ScenePlugin};
use murder::selection::{Selection, SelectionPlugin};

fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .register_type::<PointLight>()
        .register_type::<DirectionalLight>()
        .init_resource::<StatusMessage>()
        .add_plugins((ScenePlugin, SelectionPlugin, HistoryPlugin));
    app.update();
    app
}

fn names(world: &mut World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query_filtered::<&Name, With<EditorEntity>>()
        .iter(world)
        .map(|n| n.as_str().to_string())
        .collect();
    names.sort();
    names
}

fn named(world: &mut World, name: &str) -> Entity {
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, n)| n.as_str() == name)
        .unwrap()
        .0
}

#[test]
fn undo_and_redo_a_spawn() {
    let mut app = headless_app();
    let world = app.world_mut();
    run_action(
        world,
        &EditorAction::SpawnPrimitive(PrimitiveShape::Cylinder),
    );
    assert!(names(world).contains(&"Cylinder".to_string()));

    run_action(world, &EditorAction::Undo);
    assert!(!names(world).contains(&"Cylinder".to_string()));
    assert_eq!(world.resource::<StatusMessage>().0, "Undid: Added Cylinder");

    run_action(world, &EditorAction::Redo);
    assert!(names(world).contains(&"Cylinder".to_string()));
}

#[test]
fn undoing_a_delete_restores_the_whole_subtree() {
    let mut app = headless_app();
    let world = app.world_mut();
    let cube = named(world, "Cube");
    world.resource_mut::<Selection>().0 = Some(cube);
    run_action(world, &EditorAction::DeleteSelected);
    assert_eq!(names(world), ["Ground", "Sun"]);
    // Deleted entities don't end up in saved scenes.
    assert!(!io::serialize_scene(world).unwrap().contains("Sphere"));

    run_action(world, &EditorAction::Undo);
    assert_eq!(names(world), ["Cube", "Ground", "Sphere", "Sun"]);
    // Same entity, same hierarchy.
    assert_eq!(named(world, "Cube"), cube);
    let sphere = named(world, "Sphere");
    assert_eq!(world.get::<ChildOf>(sphere).unwrap().parent(), cube);

    run_action(world, &EditorAction::Redo);
    assert_eq!(names(world), ["Ground", "Sun"]);
}

#[test]
fn repeated_edits_of_one_field_undo_in_one_step() {
    let mut app = headless_app();
    let world = app.world_mut();
    let cube = named(world, "Cube");
    let x = FieldRef::new(
        cube,
        TypeId::of::<Transform>(),
        ".translation.x",
        FieldKind::Float,
    );
    for v in [0.5, 1.0, 1.5, 2.0] {
        run_action(
            world,
            &EditorAction::SetField(x.clone(), FieldValue::Float(v)),
        );
    }
    assert_eq!(world.resource::<History>().undo_len(), 1);
    run_action(world, &EditorAction::Undo);
    assert_eq!(world.get::<Transform>(cube).unwrap().translation.x, 0.0);
    run_action(world, &EditorAction::Redo);
    assert_eq!(world.get::<Transform>(cube).unwrap().translation.x, 2.0);
}

#[test]
fn nudges_merge_and_undo_back_to_the_start() {
    let mut app = headless_app();
    let world = app.world_mut();
    let cube = named(world, "Cube");
    world.resource_mut::<Selection>().0 = Some(cube);
    for _ in 0..5 {
        run_action(world, &EditorAction::NudgeSelected(Vec3::X));
    }
    assert_eq!(world.resource::<History>().undo_len(), 1);
    run_action(world, &EditorAction::Undo);
    assert_eq!(
        world.get::<Transform>(cube).unwrap().translation,
        Vec3::new(0.0, 0.5, 0.0)
    );
}

#[test]
fn a_new_action_after_undo_drops_redo_and_frees_the_entity() {
    let mut app = headless_app();
    let world = app.world_mut();
    run_action(world, &EditorAction::SpawnPrimitive(PrimitiveShape::Cube));
    let spawned = world.resource::<Selection>().0.unwrap();
    run_action(world, &EditorAction::Undo);
    run_action(world, &EditorAction::SpawnPointLight);
    assert!(!world.resource::<History>().can_redo());
    // The undone cube can never come back, so it's really despawned.
    assert!(world.get_entity(spawned).is_err());
}
