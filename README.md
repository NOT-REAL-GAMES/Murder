# NOT READY FOR PRODUCTION USE
All code shown is presented as proof-of-concept and ***will be*** subject to change.

---

<p align="center"><img src="murder-logo.svg" alt="Murder logo" width="200"></p>


# Murder
### The word 'Murder' is defined by Oxford Languages as:
1.  ~~The unlawful premeditated killing of one human being by another.~~
2.  *(informal) A very difficult or unpleasant task or experience.*
3.  **A group of crows.**

---

### Murder is an editor for Bevy, built in Bevy.

This is the second iteration, started from scratch in November 2026 on **upstream Bevy 0.20** and **stable Rust**. No fork, no nightly. The first proof of concept lives on in the git history.

---

![The Murder editor: hierarchy, 3D viewport and inspector](docs/screenshot.png)

# Running it

```sh
cargo run
```

On Linux you need the usual Bevy system packages (`libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`). The first build compiles all of Bevy and takes a while.

| Input | What it does |
| --- | --- |
| Right-drag in the viewport | Fly the camera (WASD to move, Q/E down/up, Shift to go faster) |
| Left-click an object or a hierarchy row | Select it |
| Arrow keys (Shift for bigger steps, Ctrl+Up/Down for height) | Nudge the selection |
| Delete / Esc | Delete / deselect |
| Ctrl+Z / Ctrl+Shift+Z (or Ctrl+Y) | Undo / redo |
| Ctrl+S / Ctrl+O | Save / load `assets/scenes/untitled.scn.ron` |
| Inspector fields | Click to type a value, Enter to apply. Rotation is in degrees |

# How it's put together

Each concern is its own plugin in `src/`:

- `scene` holds the *edited* scene. Anything the user authors carries `EditorEntity`, which is how the editor tells its own UI apart from your content. Authoring components such as `Primitive` are small and serializable; meshes and materials are derived from them.
- `selection` tracks what is selected.
- `actions` is the one door every change goes through (`EditorAction`). Toolbar buttons and shortcuts both trigger it.
- `history` records a reversible `Change` for each action. Deleting marks entities with Bevy's `Disabled` instead of despawning them, so undo keeps entity ids stable.
- `fields` reads and writes single component fields through reflection; the inspector and undo both use it.
- `io` saves and loads scenes with Bevy's world serialization, writing only an allowlist of authoring components.
- `viewport` renders the scene into a UI node (`ViewportNode`), handles picking, the fly camera and gizmos.
- `ui` is the shell, built with BSN and the Feathers widget set.

# Roadmap

Roughly in order:

1. ~~**Editable inspector.**~~ Numbers and toggles are editable; enum pickers, color pickers and renaming are still to do.
2. ~~**Undo/redo.**~~ Done for spawn, delete, move and field edits. Loading a scene clears the history.
3. **Transform gizmos.** Drag handles for move/rotate/scale in the viewport.
4. **Hierarchy editing.** Rename, reparent by drag and drop, multi-select, scrolling.
5. **Project model.** Open a real Bevy project folder, browse its assets, save scenes in BSN once the `.bsn` format ships.
6. **Play mode.** Run the edited scene with the game's own systems, then return to the saved state.
7. **Scripting.** Revisit the in-editor scripting idea from the first iteration, ideally on top of Bevy's reflection and remote protocol rather than a hand-rolled VM.

# Lessons from the first iteration

- Bevy now ships what we had to hack around: viewport-relative font sizes (`FontSize::VMin`), a camera controller, picking, an editor-style widget set, and BSN scenes.
- The Bevy fork only existed to expose `DeferredWorld` internals. Hooks and observers with `Commands` cover that need without breaking Bevy's safety rules.
- Keep editor state and scene state apart from the start, so saving, play mode and undo stay tractable.

---

# FAQ

### Will this be uploaded to crates.io?

Short answer: *very* unlikely on my watch.

This is because Murder is meant to be an independent foundation that is in pretty much every way complementary to Bevy, yet remains a separate project for a single-executable game engine that is designed to be as accessible as possible.

As such, we believe it's in the best interest of all parties involved that it stays separate from the registry, so as to give the impression that the end product of the game engine is the executable produced by the framework, rather than the framework itself.

### So is this like the Bevy equivalent to Redot?

This project is (and will forever be) completely dependant on Bevy as it has been from the start. The Murder team commends Godot's decision, and hopes this sets a standard for more game companies to stand for egalitarianism on all fronts.

### Are you delusional?

As a matter of fact, I do have delusions of grandeur, but I can assure you it will not affect this project in any way.
