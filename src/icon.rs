//! Sets the Murder logo as the window icon.
//!
//! Bevy has no window-icon API yet, so this reaches into winit directly.

use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::NonSendMarker;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;

/// The logo, rendered from `murder-logo.svg`.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

pub struct WindowIconPlugin;

impl Plugin for WindowIconPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_window_icon.run_if(run_once_when_window_exists));
    }
}

/// Keeps trying until the primary window's winit handle exists, then stops.
fn run_once_when_window_exists(
    mut done: Local<bool>,
    window: Option<Single<Entity, With<PrimaryWindow>>>,
) -> bool {
    let Some(window) = window else { return false };
    if *done {
        return false;
    }
    let ready = WINIT_WINDOWS.with_borrow(|windows| windows.get_window(*window).is_some());
    *done = ready;
    ready
}

fn set_window_icon(window: Single<Entity, With<PrimaryWindow>>, _main_thread: NonSendMarker) {
    let icon = match decode_icon() {
        Ok(icon) => icon,
        Err(err) => {
            warn!("Couldn't load the window icon: {err}");
            return;
        }
    };
    WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(winit_window) = windows.get_window(*window) {
            winit_window.set_window_icon(Some(icon));
        }
    });
}

fn decode_icon() -> Result<winit::window::Icon, String> {
    let image = Image::from_buffer(
        ICON_PNG,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    )
    .map_err(|e| e.to_string())?;
    let rgba = image
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        .into_rgba8();
    let (width, height) = rgba.dimensions();
    winit::window::Icon::from_rgba(rgba.into_raw(), width, height).map_err(|e| e.to_string())
}
