# Bevy client

The native client renders `/api/v1/map_state` as a 3D tabletop (orbit camera, battlemap floor texture from `map.background`, extruded walls, doors/windows, water/lava, tokens or glTF figures) and draws 2D egui panels for login, actions, combat log, sheets, chat, notebook, merchant, builder, and DM/edit tools. The first map load fits the orbit camera to the board.

```bash
./start_native.sh dnd_pvp
cargo run --manifest-path client/Cargo.toml -- --server http://127.0.0.1:5002
```

Controls:

- Right-drag orbit, middle-drag pan, wheel zoom
- Left-click a token or square to select
- Select a token to open the bottom action bar: Common / Actions / Spells / Items / Interact
- Spells are grouped by slot level; click a tile, then a target on the map. Esc cancels targeting
- Action tiles post `/api/v1/action`
- Click a destination square to preview `/path` then Enter/Space confirms the move
- While targeting, square clicks preview `/target` and submit the pending action
- F12 saves a screenshot of the native window

The client polls `GET /api/v1/events` and refetches `/map_state` after movement, turn, and refresh events.

Remaining play, DM, and 3D work is specified in the engine checkout at `docs/NATIVE_CLIENT_DESIGN.md`. Agents implementing native parity should follow that document rather than extending the prototype `ui.rs` / `scene.rs` dumps.
