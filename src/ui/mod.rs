//! The editor shell: toolbar, hierarchy, viewport, inspector and status bar.
//!
//! The static layout is written with BSN. Panels whose contents depend on the
//! scene (hierarchy, inspector) are rebuilt by their own systems.

pub mod hierarchy;
pub mod inspector;

use bevy::feathers::{
    FeathersPlugins,
    containers::{pane, pane_body, pane_header},
    controls::FeathersButton,
    dark_theme::create_dark_theme,
    display::{caption, label, label_dim},
    theme::{ThemeBackgroundColor, UiTheme},
    tokens,
};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::actions::{EditorAction, StatusMessage};
use crate::scene::PrimitiveShape;
use crate::viewport::ViewportSlot;

pub use hierarchy::HierarchyList;
pub use inspector::InspectorBody;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FeathersPlugins)
            .insert_resource(UiTheme(create_dark_theme()))
            .add_systems(Startup, (spawn_ui_camera, editor_root.spawn()))
            .add_systems(
                Update,
                (
                    hierarchy::rebuild_hierarchy,
                    (
                        inspector::rebuild_inspector,
                        inspector::sync_inspector_values,
                    )
                        .chain(),
                    update_status_bar.run_if(resource_changed::<StatusMessage>),
                    scroll_panels,
                ),
            );
    }
}

/// Marks the status bar text.
#[derive(Component, Default, Clone)]
pub struct StatusText;

fn spawn_ui_camera(mut commands: Commands) {
    // Explicit, so UI never lays itself out against the viewport camera's render target.
    commands.spawn((Name::new("UI Camera"), Camera2d, IsDefaultUiCamera));
}

fn update_status_bar(status: Res<StatusMessage>, mut text: Query<&mut Text, With<StatusText>>) {
    for mut text in &mut text {
        text.0.clone_from(&status.0);
    }
}

fn editor_root() -> impl Scene {
    bsn! {
        Node {
            width: vw(100),
            height: vh(100),
            max_height: vh(100),
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            overflow: Overflow::clip(),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
        Children [
            @toolbar()
            --
            // `flex_basis: 0` + `min_*: 0` keep panels from growing to fit their content,
            // which matters for the viewport: its image is sized from the node every frame.
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                column_gap: px(4),
                padding: px(4),
            }
            Children [
                @hierarchy_pane()
                --
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    min_height: px(0),
                    overflow: Overflow::clip(),
                }
                ViewportSlot
                --
                @inspector_pane()
            ]
            --
            @status_bar()
        ]
    }
}

fn toolbar() -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(4),
            padding: px(4),
            flex_shrink: 0.0,
        }
        Children [
            @label("Murder")
            --
            Node { width: px(12) }
            --
            @action_button("Cube", EditorAction::SpawnPrimitive(PrimitiveShape::Cube))
            --
            @action_button("Sphere", EditorAction::SpawnPrimitive(PrimitiveShape::Sphere))
            --
            @action_button("Plane", EditorAction::SpawnPrimitive(PrimitiveShape::Plane))
            --
            @action_button("Cylinder", EditorAction::SpawnPrimitive(PrimitiveShape::Cylinder))
            --
            @action_button("Light", EditorAction::SpawnPointLight)
            --
            @action_button("Delete", EditorAction::DeleteSelected)
            --
            Node { width: px(12) }
            --
            @action_button("Undo", EditorAction::Undo)
            --
            @action_button("Redo", EditorAction::Redo)
            --
            Node { flex_grow: 1.0 }
            --
            @action_button("Load", EditorAction::Load)
            --
            @action_button("Save", EditorAction::Save)
        ]
    }
}

/// A toolbar button that triggers an [`EditorAction`].
fn action_button(text: &'static str, action: EditorAction) -> impl Scene {
    bsn! {
        @FeathersButton
        on(move |_: On<Activate>, mut commands: Commands| {
            commands.trigger(action.clone());
        })
        Children [ @caption(text) ]
    }
}

fn hierarchy_pane() -> impl Scene {
    bsn! {
        @pane()
        Node { width: px(260), flex_shrink: 0.0, min_height: px(0), overflow: Overflow::clip() }
        Children [
            @pane_header() Children [ @label("Hierarchy") ]
            --
            @pane_body()
            Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), row_gap: px(1) }
            WheelScroll
            HierarchyList
        ]
    }
}

fn inspector_pane() -> impl Scene {
    bsn! {
        @pane()
        Node { width: px(340), flex_shrink: 0.0, min_height: px(0), overflow: Overflow::clip() }
        Children [
            @pane_header() Children [ @label("Inspector") ]
            --
            @pane_body()
            Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y() }
            WheelScroll
            InspectorBody
        ]
    }
}

fn status_bar() -> impl Scene {
    bsn! {
        Node {
            padding: UiRect::axes(px(8), px(4)),
            flex_shrink: 0.0,
        }
        Children [
            @label_dim("Right-drag in the viewport to fly (WASD, Q/E). Arrows nudge, Delete removes, Ctrl+Z / Ctrl+Shift+Z undo and redo, Ctrl+S saves.")
            StatusText
        ]
    }
}

/// Panels that scroll with the mouse wheel while hovered.
#[derive(Component, Default, Clone)]
#[require(Hovered, ScrollPosition)]
pub struct WheelScroll;

fn scroll_panels(
    wheel: Res<AccumulatedMouseScroll>,
    mut panels: Query<(&Hovered, &mut ScrollPosition, &ComputedNode), With<WheelScroll>>,
) {
    if wheel.delta.y == 0.0 {
        return;
    }
    let lines = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * 24.0,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    for (hovered, mut position, computed) in &mut panels {
        if !hovered.0 {
            continue;
        }
        let max = ((computed.content_size() - computed.size()) * computed.inverse_scale_factor())
            .y
            .max(0.0);
        position.y = (position.y - lines).clamp(0.0, max);
    }
}
