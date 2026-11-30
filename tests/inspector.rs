//! The inspector's reflection walk and field editing, without a window.

use std::any::TypeId;

use bevy::prelude::*;
use murder::actions::{EditorAction, StatusMessage, run_action};
use murder::fields::{FieldKind, FieldRef, FieldValue};
use murder::scene::{Primitive, ScenePlugin};
use murder::selection::SelectionPlugin;
use murder::ui::inspector::{InspectorRow, inspect};

fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .register_type::<PointLight>()
        .register_type::<DirectionalLight>()
        .init_resource::<StatusMessage>()
        .add_plugins((ScenePlugin, SelectionPlugin, murder::history::HistoryPlugin));
    app.update();
    app
}

fn named(world: &mut World, name: &str) -> Entity {
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, n)| n.as_str() == name)
        .unwrap()
        .0
}

fn fields(rows: &[InspectorRow]) -> Vec<(String, FieldRef)> {
    rows.iter()
        .filter_map(|row| match row {
            InspectorRow::Fields { label, fields, .. } => Some(
                fields
                    .iter()
                    .map(|(axis, f)| (format!("{label}.{axis}"), f.clone()))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn cube_exposes_transform_and_color_fields() {
    let mut app = headless_app();
    let world = app.world_mut();
    let cube = named(world, "Cube");
    let rows = inspect(world, cube);
    let fields = fields(&rows);
    let labels: Vec<&str> = fields.iter().map(|(l, _)| l.as_str()).collect();
    for expected in [
        "translation.x",
        "rotation (deg).y",
        "scale.z",
        "color.red",
        "color.alpha",
    ] {
        assert!(
            labels.contains(&expected),
            "missing {expected} in {labels:?}\n{rows:#?}"
        );
    }

    // Every field the inspector offers can actually be read.
    for (label, field) in &fields {
        assert!(
            field.read(world).is_some(),
            "{label} at {:?} is unreadable",
            field.path
        );
    }
}

#[test]
fn set_field_edits_the_component() {
    let mut app = headless_app();
    let world = app.world_mut();
    let cube = named(world, "Cube");
    let transform = TypeId::of::<Transform>();

    let x = FieldRef::new(cube, transform, ".translation.x", FieldKind::Float);
    run_action(world, &EditorAction::SetField(x, FieldValue::Float(2.5)));
    assert_eq!(world.get::<Transform>(cube).unwrap().translation.x, 2.5);

    let yaw = FieldRef::new(cube, transform, ".rotation", FieldKind::TransformAngle(1));
    run_action(
        world,
        &EditorAction::SetField(yaw.clone(), FieldValue::Float(1.0)),
    );
    let FieldValue::Float(read_back) = yaw.read(world).unwrap() else {
        panic!("angle should be a float");
    };
    assert!((read_back - 1.0).abs() < 1e-5);

    let red = fields(&inspect(world, cube))
        .into_iter()
        .find(|(label, _)| label == "color.red")
        .unwrap()
        .1;
    run_action(world, &EditorAction::SetField(red, FieldValue::Float(0.1)));
    let color = world.get::<Primitive>(cube).unwrap().color.to_srgba();
    assert!((color.red - 0.1).abs() < 1e-6, "{color:?}");
}

#[test]
fn light_shadow_toggle_is_a_checkbox() {
    let mut app = headless_app();
    let world = app.world_mut();
    let sun = named(world, "Sun");
    let shadows = fields(&inspect(world, sun))
        .into_iter()
        .find(|(label, _)| label.starts_with("shadow_maps_enabled"))
        .expect("shadow toggle")
        .1;
    assert_eq!(shadows.kind, FieldKind::Bool);
    run_action(
        world,
        &EditorAction::SetField(shadows, FieldValue::Bool(false)),
    );
    assert!(
        !world
            .get::<DirectionalLight>(sun)
            .unwrap()
            .shadow_maps_enabled
    );
}

#[test]
fn light_inspector_hides_render_internals_and_keeps_text_short() {
    let mut app = headless_app();
    app.register_type::<bevy::light::CascadeShadowConfig>()
        .register_type::<bevy::light::Cascades>()
        .register_type::<bevy::camera::primitives::CascadesFrusta>()
        .register_type::<bevy::camera::visibility::CascadesVisibleEntities>();
    // Shadow cascades and frusta are filled in by the renderer; add the usual ones by hand.
    let world = app.world_mut();
    let sun = named(world, "Sun");
    world.entity_mut(sun).insert((
        bevy::light::CascadeShadowConfig::default(),
        bevy::light::Cascades::default(),
        bevy::camera::primitives::CascadesFrusta::default(),
        bevy::camera::visibility::CascadesVisibleEntities::default(),
    ));
    let rows = inspect(world, sun);

    let headers: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r {
            InspectorRow::Header(h) => Some(h.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        headers.iter().all(|h| !h.contains("Cascade")),
        "render internals should be collapsed: {headers:?}"
    );
    assert!(headers.contains(&"DirectionalLight"), "{headers:?}");

    for row in &rows {
        if let InspectorRow::Text { text, .. } = row
            && !matches!(rows.last(), Some(InspectorRow::Text { text: last, .. }) if last == text)
        {
            assert!(!text.contains('\n'), "multi-line value: {text}");
            assert!(text.chars().count() <= 48, "value too long: {text}");
        }
    }
}
