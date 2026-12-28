# n20-native

Native Natural20 client: a JSON REST backend plus a Bevy 3D tabletop with 2D UI overlays.

The REST process owns the live campaign (`GameManagement`). Do not run it against the same campaign save directory as the Flask web VTT at the same time.

## Setup

From the engine checkout (with `n20-webapp` and `user_levels` submodules):

```bash
pip install -e .
pip install -e ./n20-webapp
pip install -e ./n20-native
```

A current stable Rust toolchain is required for the Bevy client.

## Run

```bash
./n20-native/start_native.sh dnd_pvp
# in another terminal
./n20-native/start_client.sh
```

Default REST port is **5002**. Login with a campaign account (`dm` / `admin` on bundled templates).

## API

See [docs/REST_API.md](docs/REST_API.md). Native clients use `/api/v1/*` and poll `/api/v1/events`.

Parity gaps versus the Flask VTT are listed in the engine checkout at `docs/NATIVE_PARITY_AUDIT.md`. The implementation spec for remaining native work is `docs/NATIVE_CLIENT_DESIGN.md`.

## Tests

```bash
cd n20-native
PYTHONPATH="../:../n20-webapp:../n20-webapp/webapp:./backend" \
  TEMPLATE_DIR="../templates" pytest backend/tests
```
