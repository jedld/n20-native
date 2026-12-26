# Bevy client

The native client renders `/api/v1/map_state` as a 3D tabletop (orbit camera, extruded walls, doors/windows, water/lava, tokens or glTF figures) and draws 2D egui panels for login, actions, combat log, sheets, chat, notebook, merchant, builder, and DM/edit tools.

```bash
./start_native.sh dnd_pvp
cargo run --manifest-path client/Cargo.toml -- --server http://127.0.0.1:5002
```

Controls:

- Right-drag orbit, middle-drag pan, wheel zoom
- Left-click a token or square to select
- Action bar, spell, and item buttons post `/api/v1/action`
- Click a destination square to preview `/path` then Enter/Space confirms the move
- While targeting, square clicks preview `/target` and submit the pending action

The client polls `GET /api/v1/events` and refetches `/map_state` after movement, turn, and refresh events.
