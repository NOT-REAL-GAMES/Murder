//! The hierarchy panel: a tree of every entity in the edited scene.

use bevy::feathers::display::label;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;

use crate::scene::EditorEntity;
use crate::selection::Selection;

/// The container the hierarchy rows are spawned into.
#[derive(Component, Default, Clone)]
pub struct HierarchyList;

/// A row in the hierarchy, pointing at the scene entity it represents.
#[derive(Component, Clone, Copy)]
pub struct HierarchyRow(pub Entity);

/// One line of the hierarchy, in display order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HierarchyLine {
    pub entity: Entity,
    pub depth: usize,
    pub name: String,
}

/// Flattens the edited scene into display order: roots sorted by spawn order, children under their parent.
pub fn hierarchy_lines(
    roots: impl IntoIterator<Item = Entity>,
    children_of: impl Fn(Entity) -> Vec<Entity>,
    name_of: impl Fn(Entity) -> String,
) -> Vec<HierarchyLine> {
    let mut roots: Vec<Entity> = roots.into_iter().collect();
    roots.sort_by_key(|e| e.index());
    let mut lines = Vec::new();
    let mut stack: Vec<(Entity, usize)> = roots.into_iter().rev().map(|e| (e, 0)).collect();
    while let Some((entity, depth)) = stack.pop() {
        lines.push(HierarchyLine {
            entity,
            depth,
            name: name_of(entity),
        });
        for child in children_of(entity).into_iter().rev() {
            stack.push((child, depth + 1));
        }
    }
    lines
}

/// Rebuilds the rows when the scene's shape, names or the selection change.
pub(super) fn rebuild_hierarchy(
    mut commands: Commands,
    list: Single<Entity, With<HierarchyList>>,
    rows: Query<Entity, With<HierarchyRow>>,
    scene: Query<(Entity, Option<&Name>, Option<&ChildOf>, Option<&Children>), With<EditorEntity>>,
    selection: Res<Selection>,
    mut last: Local<Option<(Vec<HierarchyLine>, Option<Entity>)>>,
) {
    let roots = scene
        .iter()
        .filter(|(_, _, parent, _)| parent.is_none_or(|p| !scene.contains(p.parent())))
        .map(|(entity, ..)| entity);
    let lines = hierarchy_lines(
        roots,
        |entity| {
            scene
                .get(entity)
                .ok()
                .and_then(|(_, _, _, children)| children)
                .map(|children| children.iter().filter(|c| scene.contains(*c)).collect())
                .unwrap_or_default()
        },
        |entity| match scene.get(entity) {
            Ok((_, Some(name), ..)) => name.as_str().to_string(),
            _ => format!("Entity {entity}"),
        },
    );

    let state = (lines, selection.0);
    if last.as_ref() == Some(&state) {
        return;
    }

    for row in &rows {
        commands.entity(row).despawn();
    }
    for line in &state.0 {
        let selected = state.1 == Some(line.entity);
        let row = commands
            .spawn((
                HierarchyRow(line.entity),
                Node {
                    padding: UiRect {
                        left: px(6.0 + line.depth as f32 * 14.0),
                        right: px(6),
                        top: px(2),
                        bottom: px(2),
                    },
                    ..default()
                },
                BackgroundColor(if selected {
                    Color::srgb(0.55, 0.05, 0.2)
                } else {
                    Color::NONE
                }),
                ChildOf(*list),
            ))
            .observe(select_row)
            .id();
        commands
            .spawn_scene(label(line.name.clone()))
            .insert((ChildOf(row), Pickable::IGNORE));
    }
    *last = Some(state);
}

fn select_row(
    click: On<PointerClick>,
    rows: Query<&HierarchyRow>,
    mut selection: ResMut<Selection>,
    mut focus: ResMut<InputFocus>,
) {
    if click.button == PointerButton::Primary
        && let Ok(row) = rows.get(click.entity)
    {
        selection.0 = Some(row.0);
        focus.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn children_follow_their_parent() {
        let mut world = World::new();
        let a = world.spawn(Name::new("a")).id();
        let b = world.spawn(Name::new("b")).id();
        let a1 = world.spawn((Name::new("a1"), ChildOf(a))).id();
        let a1x = world.spawn((Name::new("a1x"), ChildOf(a1))).id();
        let a2 = world.spawn((Name::new("a2"), ChildOf(a))).id();

        let lines = hierarchy_lines(
            [b, a],
            |e| {
                world
                    .get::<Children>(e)
                    .map(|c| c.to_vec())
                    .unwrap_or_default()
            },
            |e| world.get::<Name>(e).unwrap().as_str().to_string(),
        );
        let order: Vec<(&str, usize)> = lines.iter().map(|l| (l.name.as_str(), l.depth)).collect();
        assert_eq!(
            order,
            [("a", 0), ("a1", 1), ("a1x", 2), ("a2", 1), ("b", 0)]
        );
        assert_eq!(lines[2].entity, a1x);
        assert_eq!(lines[3].entity, a2);
    }
}
