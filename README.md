# Gazette

Companion code for [Building GNOME Apps with Rust, Part 3: Your First App](https://fromthearchitect.dev/posts/gnome-rust-part-3-your-first-app/) on fromthearchitect.dev.

This is the unmodified GNOME Builder scaffold for an `io.github.fromthearchitect.gazette` GTK4 + libadwaita application, upgraded to the GNOME 50 platform (gtk4 0.11, libadwaita 0.9, runtime 50). Subsequent posts in the [Building GNOME Apps with Rust](https://fromthearchitect.dev/series/building-gnome-apps-with-rust/) series build on this foundation.

## Building

Open the project in GNOME Builder and hit Run, or build manually:

```sh
flatpak-builder --user --install --force-clean builddir io.github.fromthearchitect.gazette.json
flatpak run io.github.fromthearchitect.gazette
```

## Licence

GPL-3.0-or-later. See [`COPYING`](./COPYING).
