//! The inspector panel: a reflection-driven view of the selected entity's components.
//!
//! Every reflectable component is walked field by field. `f32` fields become
//! number inputs, `bool` fields become checkboxes, and anything else is shown
//! as text. Edits go through [`EditorAction::SetField`].
//!
//! Widgets are rebuilt only when the *shape* of the panel changes (another
//! selection, a component added or removed). Values are synced into the
//! existing widgets every frame, so dragging a number doesn't recreate it.

use std::any::TypeId;

use bevy::feathers::controls::{
    FeathersCheckbox, FeathersNumberInput, NumberInputPrecision, NumberInputValue,
};
use bevy::feathers::display::{caption, label, label_dim};
use bevy::feathers::theme::ThemeToken;
use bevy::feathers::tokens;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::reflect::ReflectRef;
use bevy::text::EditableText;
use bevy::ui::Checked;
use bevy::ui_widgets::ValueChange;

use crate::actions::EditorAction;
use crate::fields::{FieldKind, FieldRef, FieldValue};
use crate::scene::EditorEntity;
use crate::selection::Selection;

/// The container the inspector content is spawned into.
#[derive(Component, Default, Clone)]
pub struct InspectorBody;

/// Marks content spawned by the inspector, so it can be cleared.
#[derive(Component)]
struct InspectorContent;

/// Links an inspector widget to the field it edits.
#[derive(Component, Clone, Debug)]
pub struct InspectorField(pub FieldRef);

/// How deep to walk nested values before falling back to text.
const MAX_DEPTH: usize = 4;

/// One line in the inspector.
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorRow {
    /// A component's name.
    Header(String),
    /// A label followed by one or more editable fields (e.g. `translation` with X, Y, Z).
    Fields {
        label: String,
        depth: usize,
        fields: Vec<(String, FieldRef)>,
    },
    /// A read-only value.
    Text {
        label: String,
        depth: usize,
        text: String,
    },
}

/// Components the engine derives or manages itself (render caches, visibility
/// bookkeeping, shadow cascades...). They're listed by name only: their values
/// are huge, change every frame, and editing them does nothing useful.
fn is_engine_managed(type_id: TypeId, type_path: &str, short_name: &str) -> bool {
    let listed = [
        TypeId::of::<GlobalTransform>(),
        TypeId::of::<InheritedVisibility>(),
        TypeId::of::<ViewVisibility>(),
        TypeId::of::<Mesh3d>(),
        TypeId::of::<MeshMaterial3d<StandardMaterial>>(),
        TypeId::of::<EditorEntity>(),
        TypeId::of::<Children>(),
        TypeId::of::<bevy::picking::hover::PickingInteraction>(),
        TypeId::of::<bevy::transform::components::TransformTreeChanged>(),
    ]
    .contains(&type_id);
    let camera_internals = (type_path.starts_with("bevy_camera::primitives::")
        || type_path.starts_with("bevy_camera::visibility::"))
        && type_id != TypeId::of::<Visibility>();
    listed || camera_internals || short_name.contains("Cascade") || short_name.contains("Cubemap")
}

/// Read-only values are shown on one line, cut to this many characters.
const MAX_TEXT_CHARS: usize = 48;

/// Makes a value fit on one line in the panel.
fn one_line(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_TEXT_CHARS {
        flat
    } else {
        let cut: String = flat.chars().take(MAX_TEXT_CHARS - 1).collect();
        format!("{cut}…")
    }
}

/// Lays out the inspector for `entity`.
pub fn inspect(world: &World, entity: Entity) -> Vec<InspectorRow> {
    let Ok(entity_ref) = world.get_entity(entity) else {
        return Vec::new();
    };
    let registry = world.resource::<AppTypeRegistry>().read();
    let mut components = Vec::new();
    let mut derived = Vec::new();
    let mut unreflected = 0;
    for info in entity_ref
        .archetype()
        .components()
        .iter()
        .filter_map(|&id| world.components().get_info(id))
    {
        let Some(registration) = info.type_id().and_then(|id| registry.get(id)) else {
            unreflected += 1;
            continue;
        };
        let path_table = registration.type_info().type_path_table();
        let name = path_table.short_path().to_string();
        if is_engine_managed(registration.type_id(), path_table.path(), &name) {
            derived.push(name);
            continue;
        }
        let value = registration
            .data::<ReflectComponent>()
            .and_then(|reflect| reflect.reflect(entity_ref));
        components.push((name, registration.type_id(), value));
    }

    // Name and Transform first, then alphabetical.
    let rank = |name: &str| match name {
        "Name" => 0,
        "Transform" => 1,
        _ => 2,
    };
    components.sort_by(|a, b| (rank(&a.0), &a.0).cmp(&(rank(&b.0), &b.0)));

    let mut rows = Vec::new();
    for (name, type_id, value) in components {
        rows.push(InspectorRow::Header(name.clone()));
        let Some(value) = value else { continue };
        if let Some(name) = value.downcast_ref::<Name>() {
            rows.push(InspectorRow::Text {
                label: String::new(),
                depth: 0,
                text: name.as_str().to_string(),
            });
        } else if type_id == TypeId::of::<Transform>() {
            transform_rows(entity, &mut rows);
        } else {
            walk(
                entity,
                type_id,
                value.as_partial_reflect(),
                String::new(),
                String::new(),
                0,
                &mut rows,
            );
        }
    }

    if !derived.is_empty() || unreflected > 0 {
        derived.sort();
        if unreflected > 0 {
            derived.push(format!("{unreflected} unreflected"));
        }
        rows.push(InspectorRow::Header("Engine-managed".to_string()));
        rows.push(InspectorRow::Text {
            label: String::new(),
            depth: 0,
            text: derived.join(", "),
        });
    }
    rows
}

fn transform_rows(entity: Entity, rows: &mut Vec<InspectorRow>) {
    let transform = TypeId::of::<Transform>();
    let vector = |label: &str| InspectorRow::Fields {
        label: label.to_string(),
        depth: 0,
        fields: ["x", "y", "z"]
            .iter()
            .map(|axis| {
                (
                    axis.to_string(),
                    FieldRef::new(
                        entity,
                        transform,
                        format!(".{label}.{axis}"),
                        FieldKind::Float,
                    ),
                )
            })
            .collect(),
    };
    rows.push(vector("translation"));
    rows.push(InspectorRow::Fields {
        label: "rotation (deg)".to_string(),
        depth: 0,
        fields: (0..3u8)
            .map(|axis| {
                (
                    ["x", "y", "z"][axis as usize].to_string(),
                    FieldRef::new(
                        entity,
                        transform,
                        ".rotation",
                        FieldKind::TransformAngle(axis),
                    ),
                )
            })
            .collect(),
    });
    rows.push(vector("scale"));
}

/// Turns a reflected value into rows. `path` is the reflect path from the component root.
fn walk(
    entity: Entity,
    component: TypeId,
    value: &dyn PartialReflect,
    label: String,
    path: String,
    depth: usize,
    rows: &mut Vec<InspectorRow>,
) {
    let leaf = |value: &dyn PartialReflect, path: &str| -> Option<FieldRef> {
        let kind = if value.try_downcast_ref::<f32>().is_some() {
            FieldKind::Float
        } else if value.try_downcast_ref::<bool>().is_some() {
            FieldKind::Bool
        } else {
            return None;
        };
        Some(FieldRef::new(entity, component, path, kind))
    };

    if let Some(field) = leaf(value, &path) {
        rows.push(InspectorRow::Fields {
            label: label.clone(),
            depth,
            fields: vec![(String::new(), field)],
        });
        return;
    }

    // Children as (label, value, path).
    let children: Vec<(String, &dyn PartialReflect, String)> = match value.reflect_ref() {
        ReflectRef::Struct(s) => (0..s.field_len())
            .filter_map(|i| {
                Some((
                    s.name_at(i)?.to_string(),
                    s.field_at(i)?,
                    format!("{path}.{}", s.name_at(i)?),
                ))
            })
            .collect(),
        ReflectRef::TupleStruct(s) => (0..s.field_len())
            .filter_map(|i| Some((i.to_string(), s.field(i)?, format!("{path}.{i}"))))
            .collect(),
        ReflectRef::Enum(e) => {
            let fields: Vec<_> = (0..e.field_len())
                .filter_map(|i| {
                    let name = e
                        .name_at(i)
                        .map(str::to_string)
                        .unwrap_or_else(|| i.to_string());
                    Some((name.clone(), e.field_at(i)?, format!("{path}.{name}")))
                })
                .collect();
            if fields.is_empty() {
                rows.push(InspectorRow::Text {
                    label,
                    depth,
                    text: e.variant_name().to_string(),
                });
                return;
            }
            fields
        }
        _ => Vec::new(),
    };

    if children.is_empty() || depth >= MAX_DEPTH {
        rows.push(InspectorRow::Text {
            label,
            depth,
            text: one_line(&format!("{value:?}")),
        });
        return;
    }

    // Small all-number structs (vectors, colors) go on one line.
    let leaves: Vec<Option<FieldRef>> = children.iter().map(|(_, v, p)| leaf(*v, p)).collect();
    if children.len() <= 4
        && leaves
            .iter()
            .all(|l| matches!(l, Some(f) if f.kind == FieldKind::Float))
    {
        rows.push(InspectorRow::Fields {
            label,
            depth,
            fields: children
                .iter()
                .zip(leaves)
                .map(|((name, ..), field)| (name.clone(), field.unwrap()))
                .collect(),
        });
        return;
    }

    // A single-field wrapper (e.g. `Color::Srgba(..)`) doesn't need its own line.
    let (child_depth, children) = if label.is_empty() || children.len() == 1 {
        (depth, children)
    } else {
        rows.push(InspectorRow::Text {
            label: label.clone(),
            depth,
            text: String::new(),
        });
        (depth + 1, children)
    };
    for (name, child, child_path) in children {
        let name = if name == "0" { label.clone() } else { name };
        walk(
            entity,
            component,
            child,
            name,
            child_path,
            child_depth,
            rows,
        );
    }
}

/// Rows without their read-only values: if this changes, the widgets must be rebuilt.
fn shape(rows: &[InspectorRow]) -> Vec<InspectorRow> {
    rows.iter()
        .map(|row| match row {
            InspectorRow::Text { label, depth, .. } => InspectorRow::Text {
                label: label.clone(),
                depth: *depth,
                text: String::new(),
            },
            other => other.clone(),
        })
        .collect()
}

#[derive(Default)]
pub(super) struct InspectorState {
    selected: Option<Entity>,
    rows: Vec<InspectorRow>,
    shape: Vec<InspectorRow>,
}

pub(super) fn rebuild_inspector(world: &mut World, mut last: Local<Option<InspectorState>>) {
    let selected = world.resource::<Selection>().0;
    let rows = selected.map(|e| inspect(world, e)).unwrap_or_default();
    let row_shape = shape(&rows);
    if let Some(last) = last.as_ref()
        && last.selected == selected
        && last.shape == row_shape
    {
        // Same widgets; values are synced separately. Read-only text changed? Refresh it,
        // but never while the user is typing into one of the fields.
        let typing = world
            .resource::<InputFocus>()
            .get()
            .is_some_and(|e| world.get::<EditableText>(e).is_some());
        if last.rows == rows || typing {
            return;
        }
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
    let values: Vec<Vec<Option<FieldValue>>> = rows
        .iter()
        .map(|row| match row {
            InspectorRow::Fields { fields, .. } => {
                fields.iter().map(|(_, f)| f.read(world)).collect()
            }
            _ => Vec::new(),
        })
        .collect();

    let mut commands = world.commands();
    for entity in old {
        commands.entity(entity).despawn();
    }
    if selected.is_none() {
        commands
            .spawn_scene(label_dim("Nothing selected"))
            .insert((InspectorContent, ChildOf(body)));
    }
    for (row, values) in rows.iter().zip(values) {
        spawn_row(&mut commands, body, row, &values);
    }
    world.flush();
    *last = Some(InspectorState {
        selected,
        rows,
        shape: row_shape,
    });
}

fn row_node(depth: usize) -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: px(4),
        margin: UiRect::left(px(depth as f32 * 10.0)),
        min_height: px(24),
        // Never squash rows to fit the panel: that's what made text draw over
        // its neighbours. The panel scrolls instead.
        flex_shrink: 0.0,
        ..default()
    }
}

fn spawn_row(
    commands: &mut Commands,
    body: Entity,
    row: &InspectorRow,
    values: &[Option<FieldValue>],
) {
    match row {
        InspectorRow::Header(name) => {
            commands.spawn_scene(label(name.clone())).insert((
                InspectorContent,
                ChildOf(body),
                Node {
                    margin: UiRect::top(px(8)),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
        }
        InspectorRow::Text {
            label: text_label,
            depth,
            text,
        } => {
            let row = commands
                .spawn((InspectorContent, row_node(*depth), ChildOf(body)))
                .id();
            if !text_label.is_empty() {
                spawn_field_label(commands, row, text_label);
            }
            if !text.is_empty() {
                commands.spawn_scene(label_dim(text.clone())).insert((
                    ChildOf(row),
                    TextLayout::no_wrap(),
                    Node {
                        flex_grow: 1.0,
                        overflow: Overflow::clip(),
                        flex_shrink: 1.0,
                        min_width: px(0),
                        ..default()
                    },
                ));
            }
        }
        InspectorRow::Fields {
            label: text_label,
            depth,
            fields,
        } => {
            let row = commands
                .spawn((InspectorContent, row_node(*depth), ChildOf(body)))
                .id();
            spawn_field_label(commands, row, text_label);
            for ((axis, field), value) in fields.iter().zip(values) {
                spawn_field(commands, row, axis, field, *value);
            }
        }
    }
}

fn spawn_field_label(commands: &mut Commands, row: Entity, text: &str) {
    // Text doesn't clip itself, so the clipping box is a parent node.
    let cell = commands
        .spawn((
            Node {
                width: px(96),
                flex_shrink: 0.0,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(row),
        ))
        .id();
    commands
        .spawn_scene(label_dim(text.replace('_', " ")))
        .insert((ChildOf(cell), TextLayout::no_wrap()));
}

fn axis_color(axis: &str) -> Option<ThemeToken> {
    match axis {
        "x" | "red" => Some(tokens::TEXT_INPUT_X_AXIS),
        "y" | "green" => Some(tokens::TEXT_INPUT_Y_AXIS),
        "z" | "blue" => Some(tokens::TEXT_INPUT_Z_AXIS),
        "w" | "alpha" => Some(tokens::TEXT_INPUT_W_AXIS),
        _ => None,
    }
}

fn spawn_field(
    commands: &mut Commands,
    row: Entity,
    axis: &str,
    field: &FieldRef,
    value: Option<FieldValue>,
) {
    match (field.kind, value) {
        (FieldKind::Bool, value) => {
            let mut checkbox = commands.spawn_scene(bsn! {
                @FeathersCheckbox { @caption: bsn! { @caption("") } }
            });
            checkbox
                .insert((InspectorField(field.clone()), ChildOf(row)))
                .observe(on_bool_change);
            if matches!(value, Some(FieldValue::Bool(true))) {
                checkbox.insert(Checked);
            }
        }
        (kind, value) => {
            let initial = match value {
                Some(FieldValue::Float(v)) => v + 0.0,
                _ => 0.0,
            };
            let text: Option<&'static str> = match axis {
                "x" => Some("X"),
                "y" => Some("Y"),
                "z" => Some("Z"),
                "w" => Some("W"),
                "red" => Some("R"),
                "green" => Some("G"),
                "blue" => Some("B"),
                "alpha" => Some("A"),
                _ => None,
            };
            let sigil = axis_color(axis).unwrap_or(tokens::TEXT_INPUT_LABEL_BG);
            // Feathers shows a value at its full precision, so round what's displayed.
            // `NumberInputPrecision` also rounds drags to the same step.
            let precision = display_precision(kind);
            let initial = round_to(initial, precision);
            commands
                .spawn_scene(bsn! {
                    @FeathersNumberInput { @sigil_color: sigil, @label_text: text }
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                    }
                    NumberInputPrecision(precision)
                    NumberInputValue::F32(initial)
                })
                .insert((InspectorField(field.clone()), ChildOf(row)))
                .observe(on_float_change);
        }
    }
}

/// Decimal places shown for a field: angles in degrees get 2, everything else 3.
fn display_precision(kind: FieldKind) -> i32 {
    match kind {
        FieldKind::TransformAngle(_) => 2,
        _ => 3,
    }
}

fn round_to(value: f32, decimals: i32) -> f32 {
    let factor = 10f32.powi(decimals);
    // `+ 0.0` turns -0.0 into 0.0 so fields don't show "-0".
    (value * factor).round() / factor + 0.0
}

fn on_float_change(
    change: On<ValueChange<f32>>,
    fields: Query<&InspectorField>,
    mut commands: Commands,
) {
    let target = change.event_target();
    if let Ok(field) = fields.get(target) {
        commands
            .entity(target)
            .insert(NumberInputValue::F32(change.value));
        commands.trigger(EditorAction::SetField(
            field.0.clone(),
            FieldValue::Float(change.value),
        ));
    }
}

fn on_bool_change(
    change: On<ValueChange<bool>>,
    fields: Query<&InspectorField>,
    mut commands: Commands,
) {
    let target = change.event_target();
    if let Ok(field) = fields.get(target) {
        if change.value {
            commands.entity(target).insert(Checked);
        } else {
            commands.entity(target).remove::<Checked>();
        }
        commands.trigger(EditorAction::SetField(
            field.0.clone(),
            FieldValue::Bool(change.value),
        ));
    }
}

/// Copies values from the scene into existing widgets, e.g. after a nudge or an undo.
pub(super) fn sync_inspector_values(world: &mut World) {
    // Leave the fields alone while one is being typed into.
    if world
        .resource::<InputFocus>()
        .get()
        .is_some_and(|e| world.get::<EditableText>(e).is_some())
    {
        return;
    }
    let widgets: Vec<(Entity, FieldRef, Option<NumberInputValue>, bool)> = world
        .query::<(
            Entity,
            &InspectorField,
            Option<&NumberInputValue>,
            Has<Checked>,
        )>()
        .iter(world)
        .map(|(e, f, n, c)| (e, f.0.clone(), n.copied(), c))
        .collect();
    for (widget, field, number, checked) in widgets {
        match (field.read(world), number) {
            (Some(FieldValue::Float(v)), Some(NumberInputValue::F32(shown)))
                if round_to(v, display_precision(field.kind)) != shown =>
            {
                let v = round_to(v, display_precision(field.kind));
                world.entity_mut(widget).insert(NumberInputValue::F32(v));
            }
            (Some(FieldValue::Bool(v)), None) if v != checked => {
                if v {
                    world.entity_mut(widget).insert(Checked);
                } else {
                    world.entity_mut(widget).remove::<Checked>();
                }
            }
            _ => {}
        }
    }
}
