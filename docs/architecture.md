# Architecture

Lumine is a desktop application built with Rust and egui. The executable starts in `src/main.rs`; the remaining modules keep the scene model and supporting logic separate from the UI.

## Modules

| Module | Responsibility |
|---|---|
| `main` | Application state, panels, canvas interaction and rendering |
| `model` | Scene, layers, properties and editable paths |
| `shapes` | Shape generators and preset catalogue |
| `anim` | Keyframes and easing |
| `effects` | Layer effects and blend modes |
| `math` | 2D transforms and geometry helpers |
| `project` | Project loading and saving |
| `ser` | Conversion of egui types for project files |
| `undo` | Undo and redo history |
| `ui_kit` | Shared drawing and interface helpers |

## Project files

Projects are stored as JSON data with the `.lmn` extension. Geometry is rebuilt when a project is loaded; it is not stored as a rendered image.

## Build

The project uses Cargo. The GitHub Actions workflows build a Windows executable for pushes and pull requests to `main`, and publish an executable when a version tag is pushed.
