"""Native REST smoke tests against bundled templates."""


def test_health(client):
    response = client.get("/api/v1/health")
    assert response.status_code == 200
    assert response.get_json()["status"] == "ok"


def test_login_and_session(client):
    bad = client.post("/api/v1/auth/login", json={"username": "dm", "password": "nope"})
    assert bad.status_code == 401

    response = client.post("/api/v1/auth/login", json={"username": "dm", "password": "admin"})
    assert response.status_code == 200
    payload = response.get_json()
    token = payload["token"]
    session = client.get("/api/v1/session", headers={"Authorization": f"Bearer {token}"})
    assert session.status_code == 200
    body = session.get_json()
    assert body["username"] == "dm"
    assert "dm" in body["role"]


def test_map_state_requires_auth(client):
    response = client.get("/api/v1/map_state")
    assert response.status_code == 401


def test_map_state_dm(dm_client):
    response = dm_client.get("/api/v1/map_state")
    assert response.status_code == 200, response.get_data(as_text=True)
    payload = response.get_json()
    assert "map" in payload
    assert "tiles" in payload
    assert "entities" in payload
    assert "geometry" in payload


def test_maps_and_actions(dm_client):
    maps = dm_client.get("/api/v1/maps")
    assert maps.status_code == 200
    state = dm_client.get("/api/v1/map_state").get_json()
    entities = state.get("entities") or []
    if not entities:
        return
    uid = entities[0]["uid"]
    actions = dm_client.get(f"/api/v1/actions?id={uid}")
    assert actions.status_code == 200, actions.get_data(as_text=True)
    body = actions.get_json()
    assert body["id"] == uid
    assert "available_actions" in body


def test_turn_endpoints_without_battle(dm_client):
    turn = dm_client.get("/api/v1/turn")
    assert turn.status_code == 200
    order = dm_client.get("/api/v1/turn_order")
    assert order.status_code == 200
    reaction = dm_client.get("/api/v1/reaction")
    assert reaction.status_code == 200
    assert reaction.get_json()["pending"] is False


def test_sheet_and_portraits(dm_client):
    portraits = dm_client.get("/api/v1/portraits")
    assert portraits.status_code == 200
    state = dm_client.get("/api/v1/map_state").get_json()
    entities = state.get("entities") or []
    if not entities:
        return
    uid = entities[0]["uid"]
    sheet = dm_client.get(f"/api/v1/sheet?id={uid}")
    assert sheet.status_code == 200, sheet.get_data(as_text=True)
    assert sheet.get_json()["entity"]["uid"] == uid


def test_dm_spawn_catalog(dm_client):
    npcs = dm_client.get("/api/v1/available_npcs")
    assert npcs.status_code == 200, npcs.get_data(as_text=True)
    objects = dm_client.get("/api/v1/available_objects")
    assert objects.status_code == 200


def test_events_and_catalog(dm_client):
    catalog = dm_client.get("/api/v1/")
    assert catalog.status_code == 200
    routes = catalog.get_json().get("routes") or []
    paths = {row["path"] for row in routes}
    assert "/api/v1/map_state" in paths
    assert "/api/v1/action" in paths
    events = dm_client.get("/api/v1/events?after=0")
    assert events.status_code == 200
    assert "events" in events.get_json()


def test_character_builder_catalog(dm_client):
    response = dm_client.get("/api/v1/character_builder")
    assert response.status_code == 200, response.get_data(as_text=True)
    body = response.get_json()
    assert "races" in body
    assert "classes" in body


def test_combat_log_and_selection(dm_client):
    log = dm_client.get("/api/v1/combat-log")
    assert log.status_code == 200, log.get_data(as_text=True)
    assert "combat_log" in log.get_json()
    selection = dm_client.get("/api/v1/character_selection")
    assert selection.status_code == 200
    builder_items = dm_client.get("/api/v1/character_builder/items")
    assert builder_items.status_code == 200


def test_path_legendary_and_bardic(dm_client):
    state = dm_client.get("/api/v1/map_state").get_json()
    entities = state.get("entities") or []
    assert entities
    actor = entities[0]
    path = dm_client.get(
        "/api/v1/path",
        query_string={
            "from[x]": actor["x"],
            "from[y]": actor["y"],
            "to[x]": actor["x"],
            "to[y]": actor["y"],
        },
    )
    assert path.status_code == 200, path.get_data(as_text=True)
    legendary = dm_client.get("/api/v1/legendary")
    assert legendary.status_code == 200
    assert legendary.get_json()["pending"] is False
    bardic = dm_client.get("/api/v1/bardic_inspiration")
    assert bardic.status_code == 200
    assert bardic.get_json()["pending"] is False


def test_dm_spawn_and_assets(dm_client):
    npcs = dm_client.get("/api/v1/available_npcs").get_json()
    npc_type = None
    if isinstance(npcs, list) and npcs:
        first = npcs[0]
        npc_type = first if isinstance(first, str) else (first.get("type") or first.get("name"))
    elif isinstance(npcs, dict):
        rows = npcs.get("npcs") or npcs.get("available") or []
        if rows:
            first = rows[0]
            npc_type = first if isinstance(first, str) else (first.get("type") or first.get("name"))
    if npc_type:
        spawned = dm_client.post("/api/v1/spawn_npc", json={"npc_type": npc_type, "x": 0, "y": 0, "duplicate": True})
        assert spawned.status_code in {200, 400, 409}, spawned.get_data(as_text=True)
    asset = dm_client.get("/api/v1/assets/token_goblin.png")
    assert asset.status_code in {200, 404}


def test_notebook_and_undo(dm_client):
    notebook = dm_client.get("/api/v1/notebook")
    assert notebook.status_code == 200, notebook.get_data(as_text=True)
    undo = dm_client.get("/api/v1/undo/status")
    assert undo.status_code == 200
