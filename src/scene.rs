//! The edited scene: authoring components and how they turn into renderable entities.
//!
//! Authoring components are small, reflectable, serializable descriptions
//! (for example [`Primitive`]). Runtime-only components such as `Mesh3d`
//! are derived from them, so a saved scene never has to reference in-memory
//! assets.

use bevy::prelude::*;

/// Marks an entity as part of the scene being edited, as opposed to the editor itself.
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component, Default)]
pub struct EditorEntity;

/// The shape of a built-in primitive.
#[derive(Reflect, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[reflect(Default)]
pub enum PrimitiveShape {
    #[default]
    Cube,
    Sphere,
    Plane,
    Cylinder,
}

impl PrimitiveShape {
    pub const ALL: [PrimitiveShape; 4] = [
        PrimitiveShape::Cube,
        PrimitiveShape::Sphere,
        PrimitiveShape::Plane,
        PrimitiveShape::Cylinder,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PrimitiveShape::Cube => "Cube",
            PrimitiveShape::Sphere => "Sphere",
            PrimitiveShape::Plane => "Plane",
            PrimitiveShape::Cylinder => "Cylinder",
        }
    }

    fn mesh(self) -> Mesh {
        match self {
            PrimitiveShape::Cube => Cuboid::default().into(),
            PrimitiveShape::Sphere => Sphere::new(0.5).mesh().ico(5).unwrap(),
            PrimitiveShape::Plane => Plane3d::default().mesh().size(10.0, 10.0).into(),
            PrimitiveShape::Cylinder => Cylinder::default().into(),
        }
    }
}

/// A built-in mesh with a flat color. Serializable stand-in for `Mesh3d` + `MeshMaterial3d`.
#[derive(Component, Reflect, Clone, Copy, PartialEq, Debug)]
#[reflect(Component, Default)]
#[require(EditorEntity, Transform, Visibility)]
pub struct Primitive {
    pub shape: PrimitiveShape,
    pub color: Color,
}

impl Default for Primitive {
    fn default() -> Self {
        Self {
            shape: PrimitiveShape::Cube,
            color: Color::srgb(0.8, 0.8, 0.8),
        }
    }
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<EditorEntity>()
            .register_type::<Primitive>()
            .register_type::<PrimitiveShape>()
            .add_observer(build_primitive)
            .add_systems(Startup, spawn_default_scene);
    }
}

/// Derives the renderable mesh and material whenever a [`Primitive`] is inserted or replaced.
fn build_primitive(
    insert: On<Insert<Primitive>>,
    primitives: Query<&Primitive>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Ok(primitive) = primitives.get(insert.entity) else {
        return;
    };
    commands.entity(insert.entity).insert((
        Mesh3d(meshes.add(primitive.shape.mesh())),
        MeshMaterial3d(materials.add(primitive.color)),
    ));
}

/// The bundle used for a new primitive in the edited scene.
pub fn primitive_bundle(shape: PrimitiveShape, transform: Transform) -> impl Bundle {
    (
        Name::new(shape.label()),
        Primitive { shape, ..default() },
        transform,
    )
}

/// The bundle used for a new point light in the edited scene.
pub fn point_light_bundle(transform: Transform) -> impl Bundle {
    (
        Name::new("Point Light"),
        EditorEntity,
        PointLight {
            shadow_maps_enabled: true,
            ..default()
        },
        transform,
    )
}

/// A small starter scene so a fresh editor isn't an empty void.
pub fn spawn_default_scene(mut commands: Commands) {
    commands.spawn((
        Name::new("Ground"),
        Primitive {
            shape: PrimitiveShape::Plane,
            color: Color::srgb(0.3, 0.32, 0.35),
        },
        Transform::default(),
    ));
    commands
        .spawn(primitive_bundle(
            PrimitiveShape::Cube,
            Transform::from_xyz(0.0, 0.5, 0.0),
        ))
        .with_child(primitive_bundle(
            PrimitiveShape::Sphere,
            Transform::from_xyz(0.0, 1.0, 0.0),
        ));
    commands.spawn((
        Name::new("Sun"),
        EditorEntity,
        DirectionalLight {
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
