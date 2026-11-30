//! Murder: an editor for Bevy, made in Bevy.
//!
//! The editor is split into small plugins so each concern can grow on its own:
//!
//! - [`scene`]: the *edited* scene. Everything the user authors carries
//!   [`scene::EditorEntity`], which is how the editor tells its own UI apart
//!   from the user's content.
//! - [`selection`]: what is currently selected.
//! - [`actions`]: every user-facing operation (spawn, delete, save, load…)
//!   goes through an [`actions::EditorAction`] event. This is the seam where
//!   undo/redo will plug in.
//! - [`io`]: saving and loading scenes as `.scn.ron` files.
//! - [`viewport`]: the 3D view, its camera, picking and gizmos.
//! - [`ui`]: the editor shell (toolbar, hierarchy, inspector, status bar).

pub mod actions;
pub mod fields;
pub mod history;
pub mod icon;
pub mod io;
pub mod scene;
pub mod selection;
pub mod ui;
pub mod viewport;

use bevy::prelude::*;

/// Everything Murder needs on top of [`DefaultPlugins`].
pub struct MurderPlugin;

impl Plugin for MurderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            scene::ScenePlugin,
            selection::SelectionPlugin,
            actions::ActionsPlugin,
            history::HistoryPlugin,
            viewport::ViewportPlugin,
            ui::UiPlugin,
        ));
    }
}
