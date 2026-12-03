# Hand, Knee & Foot

A desktop scorer for the card games **Hand & Foot** and **Hand, Knee & Foot**,
for macOS, Linux and Windows.

- `crates/hkf-core`: all rules, scoring, validation and saving (no UI).
- `apps/dioxus`: the Dioxus desktop app.
- `shared/theme`: the Midnight felt stylesheet and bundled fonts, shared by the apps.

## Run it

```sh
cargo run -p hkf-dioxus
