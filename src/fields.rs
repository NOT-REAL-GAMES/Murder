//! Reading and writing individual fields of components through reflection.
//!
//! The inspector edits the scene one field at a time. A [`FieldRef`] names a
//! field (entity, component type, reflect path) and a [`FieldValue`] holds a
//! value for it. Keeping edits this small makes them easy to undo.

use std::any::TypeId;

use bevy::prelude::*;
use bevy::reflect::GetPath;

/// How a field is edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// An `f32` at a reflect path.
    Float,
    /// A `bool` at a reflect path.
    Bool,
    /// One Euler angle, in degrees, of `Transform::rotation`: 0 = X (pitch), 1 = Y (yaw), 2 = Z (roll).
    TransformAngle(u8),
}

/// A single editable field of a component on an entity.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FieldRef {
    pub entity: Entity,
    pub component: TypeId,
    /// A `bevy_reflect` path into the component, e.g. `.translation.x`. Unused for angles.
    pub path: String,
    pub kind: FieldKind,
}

/// A value read from or written to a [`FieldRef`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldValue {
    Float(f32),
    Bool(bool),
}

impl FieldRef {
    pub fn new(
        entity: Entity,
        component: TypeId,
        path: impl Into<String>,
        kind: FieldKind,
    ) -> Self {
        Self {
            entity,
            component,
            path: path.into(),
            kind,
        }
    }

    /// Reads the field's current value.
    pub fn read(&self, world: &World) -> Option<FieldValue> {
        let registry = world.resource::<AppTypeRegistry>().read();
        let reflect_component = registry.get(self.component)?.data::<ReflectComponent>()?;
        let component = reflect_component.reflect(world.get_entity(self.entity).ok()?)?;
        match self.kind {
            FieldKind::TransformAngle(axis) => {
                let transform = component.downcast_ref::<Transform>()?;
                Some(FieldValue::Float(
                    euler_xyz(transform.rotation)[axis as usize].to_degrees(),
                ))
            }
            FieldKind::Float => component
                .reflect_path(self.path.as_str())
                .ok()?
                .try_downcast_ref::<f32>()
                .map(|v| FieldValue::Float(*v)),
            FieldKind::Bool => component
                .reflect_path(self.path.as_str())
                .ok()?
                .try_downcast_ref::<bool>()
                .map(|v| FieldValue::Bool(*v)),
        }
    }

    /// Writes `value` into the field. Returns the previous value, or `None` if nothing was written.
    pub fn write(&self, world: &mut World, value: FieldValue) -> Option<FieldValue> {
        let old = self.read(world)?;
        let registry = world.resource::<AppTypeRegistry>().clone();
        let registry = registry.read();
        let reflect_component = registry.get(self.component)?.data::<ReflectComponent>()?;
        let mut entity = world.get_entity_mut(self.entity).ok()?;
        let mut component = reflect_component.reflect_mut(&mut entity)?;
        match (self.kind, value) {
            (FieldKind::TransformAngle(axis), FieldValue::Float(angle)) => {
                let transform = component.downcast_mut::<Transform>()?;
                let mut euler = euler_xyz(transform.rotation);
                euler[axis as usize] = angle.to_radians();
                transform.rotation = Quat::from_euler(EulerRot::YXZ, euler[1], euler[0], euler[2]);
            }
            (FieldKind::Float, FieldValue::Float(v)) => {
                *component
                    .reflect_path_mut(self.path.as_str())
                    .ok()?
                    .try_downcast_mut::<f32>()? = v;
            }
            (FieldKind::Bool, FieldValue::Bool(v)) => {
                *component
                    .reflect_path_mut(self.path.as_str())
                    .ok()?
                    .try_downcast_mut::<bool>()? = v;
            }
            _ => return None,
        }
        Some(old)
    }
}

/// Euler angles of a rotation as `[x, y, z]` radians, using the YXZ order editors usually show.
pub fn euler_xyz(rotation: Quat) -> [f32; 3] {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    // `+ 0.0` turns -0.0 into 0.0 so fields don't show "-0".
    [x + 0.0, y + 0.0, z + 0.0]
}
