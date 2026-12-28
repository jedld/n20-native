"""Compose the native REST process on top of the webapp game singleton."""

from __future__ import annotations

import os

from flask import request
from flask_cors import CORS

from n20_native.auth import apply_bearer_session, json_body_as_form, require_login
from n20_native.events import install_socket_tap
from n20_native.remount import remount_json_routes
from n20_native.twins import twins_bp


def create_app():
    """Import the webapp (campaign load + GameManagement) and add `/api/v1`."""
    os.environ.setdefault("N20_NATIVE", "1")
    import webapp.app as webapp_mod

    app = webapp_mod.app
    socketio = webapp_mod.socketio
    # The HTML VTT redirects anonymous browsers to /login. Native JSON calls
    # must reach `/api/v1` so this process can answer 401 itself.
    if "/api/v1" not in webapp_mod.ALLOWED_PREFIXES:
        webapp_mod.ALLOWED_PREFIXES.append("/api/v1")
    # Flask serves webapp/static at `/` (static_url_path='/'), so action and
    # spell icons are `/actions/*.png` and `/spells/*.png`.
    for prefix in ("/static/", "/actions/", "/spells/"):
        if prefix not in webapp_mod.ALLOWED_PREFIXES:
            webapp_mod.ALLOWED_PREFIXES.append(prefix)
    CORS(app, resources={r"/api/*": {"origins": "*", "supports_credentials": True}})

    install_socket_tap(socketio)
    app.register_blueprint(twins_bp)
    catalog = remount_json_routes(app)

    # Friendly aliases for remounted paths whose original URL already had /api.
    view = app.view_functions.get("battle.combat_log") or app.view_functions.get("combat_log")
    if view is not None and "/api/v1/combat-log" not in {rule.rule for rule in app.url_map.iter_rules()}:
        app.add_url_rule("/api/v1/combat-log", endpoint="native.combat_log", view_func=view, methods=["GET"])
        catalog.append({"path": "/api/v1/combat-log", "methods": ["GET"], "source": "/api/combat-log"})
    for rule in app.url_map.iter_rules():
        if str(rule.rule).startswith("/api/v1"):
            methods = sorted(m for m in (rule.methods or set()) if m not in {"HEAD", "OPTIONS"})
            catalog.append({"path": rule.rule, "methods": methods, "source": "native"})
    # de-duplicate catalog entries
    seen = set()
    unique = []
    for row in catalog:
        key = (row["path"], tuple(row.get("methods") or []))
        if key in seen:
            continue
        seen.add(key)
        unique.append(row)
    unique.sort(key=lambda row: row["path"])
    app.n20_native_catalog = unique

    @app.before_request
    def _native_auth():
        if not request.path.startswith("/api/v1"):
            return None
        apply_bearer_session()
        json_body_as_form()
        return require_login()

    return app, socketio
