# Native REST API

Base URL: `http://127.0.0.1:5002/api/v1`

Auth: `POST /auth/login` with JSON `{username, password}` returns `{token, status, username, role}`. Send `Authorization: Bearer <token>` on later calls. Cookie sessions from the same process also work.

The catalogue at `GET /api/v1/` lists remounted webapp JSON routes plus native twins.

## Session

| Method | Path | Notes |
|---|---|---|
| GET | `/health` | Liveness |
| POST | `/auth/login` | Issues bearer token |
| POST | `/auth/logout` | Revokes token |
| GET | `/session` | Username, role, map, POV, controlled entities |
| GET | `/character_selection` | Selectable PCs / sidekicks |
| POST | `/select_character` | JSON `{character, sidekick?, team?}` |

## Map

| Method | Path | Notes |
|---|---|---|
| GET | `/map_state` | Same JSON as web `/map_state` |
| GET | `/path`, `/path/cost_map`, `/jump_info` | Movement helpers |
| POST | `/switch_map`, `/switch_pov`, `/focus` | View control |
| GET | `/maps` | Map list |
| GET | `/assets/...` | Campaign / static assets (also served at `/assets`) |
| GET | `/portraits` | POV portrait list |
| GET | `/events?after=` | Poll Socket.IO-equivalent events |
| GET | `/events/stream` | Server-sent event stream of the same payloads |

## Combat

| Method | Path | Notes |
|---|---|---|
| GET | `/actions?id=` | Structured action bar |
| POST | `/action` | Same body as web `POST /action` |
| GET | `/target` | Targeting preview (`payload` JSON query) |
| GET | `/turn`, `/turn_order`, `/combat-log` | JSON combat chrome |
| POST | `/end_turn`, `/start`, `/stop`, `/battle` | Battle flow |
| GET/POST | `/reaction` | JSON reaction window |
| GET | `/legendary` | Legendary-action phase |
| GET/POST | `/bardic_inspiration` | Bardic Inspiration prompt |
| GET | `/spells`, `/items`, `/usable_items`, `/sheet` | Pickers and sheets |

## Campaign tools

Remounted JSON webapp routes live under the same path prefix: notebook, merchant trade (`POST /merchant/...`), DM spawn/HP/saves, edit mode, undo, AI config, `/talk`. HTML-only web pages have JSON twins (`/merchant`, `/character_builder`, `/tracks`, `/equipment`).

Known REST and client gaps versus the Flask VTT are recorded in the engine checkout at `docs/NATIVE_PARITY_AUDIT.md`. Implementation contracts (twins, `/action` targeting, events) are in `docs/NATIVE_CLIENT_DESIGN.md`. `GET /add` still has no JSON twin.
