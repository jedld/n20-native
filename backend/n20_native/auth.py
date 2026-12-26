"""Bearer-token auth that maps onto the Flask session the webapp already uses."""

from __future__ import annotations

import secrets
import threading
from typing import Dict, Optional

from flask import jsonify, request, session

from webapp.blueprints.helpers.auth_utils import roles_for_username, session_username
from webapp.blueprints.helpers.runtime_state import get_current_game, get_logins
from webapp.blueprints.helpers.template_globals import entities_controlled_by

_TOKENS: Dict[str, str] = {}
_LOCK = threading.Lock()

PUBLIC_PATHS = {
    "/api/v1/health",
    "/api/v1/auth/login",
    "/api/v1",
    "/api/v1/",
}


def issue_token(username: str) -> str:
    token = secrets.token_urlsafe(32)
    with _LOCK:
        _TOKENS[token] = username
    return token


def username_for_token(token: str) -> Optional[str]:
    with _LOCK:
        return _TOKENS.get(token)


def revoke_token(token: Optional[str]) -> None:
    if not token:
        return
    with _LOCK:
        _TOKENS.pop(token, None)


def bearer_token() -> Optional[str]:
    header = request.headers.get("Authorization") or ""
    if header.lower().startswith("bearer "):
        return header.split(" ", 1)[1].strip() or None
    return request.headers.get("X-N20-Token") or request.args.get("token")


def apply_bearer_session() -> None:
    """If a bearer token is present, bind it to the Flask session username."""
    token = bearer_token()
    if not token:
        return
    username = username_for_token(token)
    if username:
        session["username"] = username


def json_body_as_form() -> None:
    """Let remounted form routes accept JSON bodies from the native client."""
    if request.method not in {"POST", "PUT", "PATCH"}:
        return
    if not request.is_json:
        return
    payload = request.get_json(silent=True)
    if not isinstance(payload, dict):
        return
    from werkzeug.datastructures import ImmutableMultiDict

    items = []
    for key, value in payload.items():
        if isinstance(value, (dict, list)):
            import json

            items.append((str(key), json.dumps(value)))
            continue
        if value is None:
            continue
        items.append((str(key), str(value)))
    if items:
        merged = list(request.form.items()) + items
        request.form = ImmutableMultiDict(merged)  # type: ignore[misc]


def require_login():
    if request.path in PUBLIC_PATHS or request.path.startswith("/api/v1/assets"):
        return None
    if request.path.startswith("/assets"):
        return None
    if not session_username():
        return jsonify({"error": "unauthorized"}), 401
    return None


def login_payload(username: str, password: str):
    logins = get_logins()
    login_info = next((row for row in logins if row["name"].lower() == username), None)
    if not login_info or login_info.get("password") != password:
        return jsonify({"error": "Invalid Login Credentials"}), 401

    session["username"] = username
    current_game = get_current_game()
    roles = login_info.get("role") or []
    if "dm" in roles:
        current_game.set_pov_entity_for_user(username, None)
        try:
            current_game.switch_map_for_user(username, current_game.get_current_battle_map().name)
        except Exception:
            pass
        from webapp.blueprints.helpers.runtime_state import get_app

        if get_app().config.get("EDIT_MODE"):
            session["edit_mode"] = True

    from webapp.blueprints.helpers.pvp import restore_player_character_for_user

    restore_player_character_for_user(username)
    current_game.ensure_user_entities_spawned(username)

    token = issue_token(username)
    user_entities = entities_controlled_by(username)
    status = "ok"
    if not user_entities and "dm" not in roles_for_username(username):
        status = "character_selection_required"
    return jsonify(
        {
            "status": status,
            "token": token,
            "username": username,
            "role": roles_for_username(username),
        }
    )
