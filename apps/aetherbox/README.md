# AETHERB0X

A standalone, original god-sandbox prototype on EIDOLITH v0.8.0 ETHELIA. This checkout adds only the opt-in app. No existing engine workspaces, native targets, save codecs or release tags are changed.

## Run the first checkpoint

From this directory, using a toolchain with Cargo, Rustfmt and Clippy:

```sh
cargo check --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
cargo run --locked --offline -- run.abr1 4507 map.png frame.abq1
```

The first mode runs a 1,000-tick trial and optionally exports a reference image and a native presentation packet. Outputs are created only if they do not already exist. PNG preview uses the engine's LUMEN CPU reference and seeded CHROMA pigment; it is not a screenshot of a physical Android display.

To drive your own world, make a plain text file with one `tick x y tool` per line, for example:

```text
# Same tick inputs execute in file order.
0 16 16 forest
1 16 16 blight
20 17 16 rain
25 17 16 lower
```

```sh
cargo run --locked --offline -- script box 32 4507 60 powers.txt custom.abr1 custom.png custom.abq1
```

Presets: `continents`, `archipelago`, `ring`, `box`, `wasteland`, `custom`. Current brushes: `raise`, `lower`, `rain`, `quench`, `ignite`, `lava`, `soil`, `sand`, `forest`, `stone`, `bloom`, `blight`. Terrain and powers use simulation units, not metric volume. Bloom and blight are opposing influences on suitable land; the real ENTROPY solver diffuses both and reduces growth under blight. Not every click is applicable to every terrain. World side is bounded to 16–128 tiles for the first checkpoint. Native gameplay UI and input gestures are not shipped yet.

[Architecture and exact engine bindings](ARCHITECTURE.md).
