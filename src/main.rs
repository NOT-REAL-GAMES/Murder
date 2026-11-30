//! Murder: an editor for Bevy, made in Bevy.

use bevy::prelude::*;
use bevy::window::WindowResolution;

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Murder".into(),
                resolution: WindowResolution::new(1600, 900),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((murder::MurderPlugin, murder::icon::WindowIconPlugin))
        .run()
}
