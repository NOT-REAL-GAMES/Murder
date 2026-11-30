//! The 3D viewport: a camera rendering into a UI node, mesh picking for selection, and gizmos.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin, FreeCameraState};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui::widget::ViewportNode;

use crate::scene::EditorEntity;
use crate::selection::Selection;

/// Render layer for editor-only visuals (gizmos) so they stay out of the UI camera.
pub const EDITOR_GIZMO_LAYER: usize = 1;

/// Marks the camera that renders the edited scene.
#[derive(Component)]
pub struct ViewportCamera;

/// Marks the UI node the viewport is displayed in. The layout spawns it; this plugin fills it in.
#[derive(Component, Default, Clone)]
pub struct ViewportSlot;

pub struct ViewportPlugin;

impl Plugin for ViewportPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MeshPickingPlugin, FreeCameraPlugin))
            .insert_resource(GlobalAmbientLight {
                brightness: 300.0,
                ..default()
            })
            .add_systems(Startup, (spawn_viewport_camera, configure_gizmos))
            .add_systems(
                Update,
                (
                    attach_viewport,
                    gate_camera_to_viewport,
                    draw_selection,
                    draw_grid,
                ),
            )
            .add_observer(select_on_click);
    }
}

fn spawn_viewport_camera(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    // The texture is resized to match the viewport node every frame by `ViewportNode`.
    let image = images.add(Image::new_target_texture(
        1,
        1,
        TextureFormat::Bgra8UnormSrgb,
        None,
    ));
    commands.spawn((
        Name::new("Viewport Camera"),
        ViewportCamera,
        Camera3d::default(),
        Camera {
            order: -1,
            ..default()
        },
        RenderTarget::Image(image.into()),
        RenderLayers::from_layers(&[0, EDITOR_GIZMO_LAYER]),
        Transform::from_xyz(6.0, 5.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        FreeCamera {
            walk_speed: 4.0,
            run_speed: 12.0,
            ..default()
        },
    ));
}

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.render_layers = RenderLayers::layer(EDITOR_GIZMO_LAYER);
}

fn attach_viewport(
    mut commands: Commands,
    slots: Query<Entity, (With<ViewportSlot>, Without<ViewportNode>)>,
    camera: Single<Entity, With<ViewportCamera>>,
) {
    for slot in &slots {
        commands
            .entity(slot)
            .insert((ViewportNode::new(*camera), Hovered::default()));
    }
}

/// Only fly the camera while the pointer is over the viewport (or a flight is already underway),
/// so right-clicking a panel doesn't grab the mouse.
fn gate_camera_to_viewport(
    slot: Query<&Hovered, With<ViewportSlot>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut camera: Query<&mut FreeCameraState, With<ViewportCamera>>,
) {
    let hovered = slot.iter().any(|hovered| hovered.0);
    for mut state in &mut camera {
        let enabled = hovered || (state.enabled && mouse.pressed(MouseButton::Right));
        if state.enabled != enabled {
            state.enabled = enabled;
        }
    }
}

/// Selects a scene entity when it's clicked in the viewport.
fn select_on_click(
    mut click: On<PointerClick>,
    editor_entities: Query<(), With<EditorEntity>>,
    mut selection: ResMut<Selection>,
    mut focus: ResMut<InputFocus>,
) {
    if click.button != PointerButton::Primary || !editor_entities.contains(click.entity) {
        return;
    }
    // The first editor entity hit wins; don't let the click bubble to its parents.
    click.propagate(false);
    selection.0 = Some(click.entity);
    // Hand the keyboard back to the editor's shortcuts.
    focus.clear();
}

fn draw_selection(
    selection: Res<Selection>,
    targets: Query<&GlobalTransform>,
    lights: Query<
        (&GlobalTransform, Has<PointLight>),
        Or<(With<PointLight>, With<DirectionalLight>)>,
    >,
    mut gizmos: Gizmos,
) {
    const SELECTED: Color = Color::srgb(1.0, 0.0, 0.3125);
    const LIGHT: Color = Color::srgb(1.0, 0.85, 0.3);

    for (transform, is_point) in &lights {
        let position = transform.translation();
        if is_point {
            gizmos.sphere(Isometry3d::from_translation(position), 0.2, LIGHT);
        } else {
            gizmos.arrow(position, position + transform.forward() * 1.5, LIGHT);
        }
    }

    if let Some(transform) = selection.0.and_then(|e| targets.get(e).ok()) {
        let transform = transform.compute_transform();
        gizmos.cube(transform.with_scale(transform.scale * 1.05), SELECTED);
        gizmos.axes(transform, 1.0);
    }
}

fn draw_grid(mut gizmos: Gizmos) {
    gizmos.grid(
        Isometry3d::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        UVec2::splat(40),
        Vec2::splat(1.0),
        Color::srgba(1.0, 1.0, 1.0, 0.08),
    );
}
