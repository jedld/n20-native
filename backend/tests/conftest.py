import os
import sys
from pathlib import Path

import pytest

NATIVE_ROOT = Path(__file__).resolve().parents[2]
ENGINE_ROOT = NATIVE_ROOT.parent
WEBAPP_ROOT = ENGINE_ROOT / "n20-webapp"

for path in (ENGINE_ROOT, WEBAPP_ROOT, WEBAPP_ROOT / "webapp", NATIVE_ROOT / "backend"):
    text = str(path)
    if text not in sys.path:
        sys.path.insert(0, text)

os.environ.setdefault("TEMPLATE_DIR", str(ENGINE_ROOT / "templates"))
os.environ.setdefault("N20_CAMPAIGNS_DIR", str(ENGINE_ROOT / "user_levels"))
os.environ.setdefault("N20_NATIVE", "1")
os.environ.setdefault("NPC_LLM_ENABLED", "0")
os.environ.setdefault("N20_NPC_BACKGROUND_LLM", "0")
os.environ.setdefault("LLM_PROVIDER", "mock")


@pytest.fixture(scope="session")
def app():
    from n20_native.app import create_app

    flask_app, _socketio = create_app()
    flask_app.config["TESTING"] = True
    return flask_app


@pytest.fixture
def client(app):
    return app.test_client()


@pytest.fixture
def dm_token(client):
    response = client.post("/api/v1/auth/login", json={"username": "dm", "password": "admin"})
    assert response.status_code == 200, response.get_data(as_text=True)
    payload = response.get_json()
    assert payload.get("token")
    return payload["token"]


@pytest.fixture
def dm_client(client, dm_token):
    client.environ_base["HTTP_AUTHORIZATION"] = f"Bearer {dm_token}"
    return client
