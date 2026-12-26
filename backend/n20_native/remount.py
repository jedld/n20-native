"""Remount existing JSON webapp routes under `/api/v1`."""

from __future__ import annotations

HTML_PATHS = {
    "/",
    "/3d",
    "/login",
    "/character_selection",
    "/character_builder",
    "/update",
    "/combat-log",
    "/turn",
    "/turn_order",
    "/actions",
    "/spells",
    "/reaction",
    "/reaction_step",
    "/info",
    "/items",
    "/pickpocket_items",
    "/merchant",
    "/add",
    "/tracks",
    "/equipment",
    "/item_card",
    "/usable_items",
    "/refresh-portraits",
    "/admin/manage_saves",
    "/admin/manage_users",
    "/edit/map_graph",
}

HTML_PREFIXES = (
    "/static/",
    "/socket.io",
    "/mcp",
    "/character_editor/",
)

SKIP_PREFIXES = (
    "/api/v1",
    "/socket.io",
)


def _is_html_rule(rule: str) -> bool:
    if rule in HTML_PATHS:
        return True
    return any(rule.startswith(prefix) for prefix in HTML_PREFIXES)


def remount_json_routes(app) -> list[dict]:
    """Copy JSON view functions onto `/api/v1` + original path.

    HTML routes stay on the underlying Flask app so this process can still
    serve assets, but the native client never needs them.
    """
    catalog = []
    existing = {rule.rule for rule in app.url_map.iter_rules()}
    for rule in list(app.url_map.iter_rules()):
        path = rule.rule
        if any(path.startswith(prefix) for prefix in SKIP_PREFIXES):
            continue
        if path.startswith("/static"):
            continue
        if _is_html_rule(path):
            continue
        methods = sorted(m for m in (rule.methods or set()) if m not in {"HEAD", "OPTIONS"})
        view = app.view_functions.get(rule.endpoint)
        if view is None:
            continue
        native_path = "/api/v1" + (path if path != "/" else "")
        if native_path in existing:
            continue
        endpoint = f"native_proxy.{rule.endpoint}.{native_path}"
        try:
            app.add_url_rule(
                native_path,
                endpoint=endpoint,
                view_func=view,
                methods=methods or ["GET"],
            )
        except Exception:
            continue
        existing.add(native_path)
        catalog.append({"path": native_path, "methods": methods, "source": path})
    return catalog
