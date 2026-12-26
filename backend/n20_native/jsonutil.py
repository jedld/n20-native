"""JSON-safe conversion helpers for native API payloads."""

from __future__ import annotations

from typing import Any


def jsonable(value: Any) -> Any:
    """Convert engine / YAML objects into JSON-serializable data."""
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, dict):
        return {str(k): jsonable(v) for k, v in value.items()}
    if isinstance(value, (list, tuple, set)):
        return [jsonable(v) for v in value]
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    item = getattr(value, "item", None)
    if callable(item):
        try:
            return jsonable(item())
        except Exception:
            pass
    to_dict = getattr(value, "to_dict", None)
    if callable(to_dict):
        try:
            return jsonable(to_dict())
        except Exception:
            pass
    uid = getattr(value, "entity_uid", None)
    if uid:
        label = None
        label_fn = getattr(value, "label", None)
        try:
            label = label_fn() if callable(label_fn) else label_fn
        except Exception:
            label = str(uid)
        return {"entity_uid": str(uid), "label": label}
    try:
        return str(value)
    except Exception:
        return None


def entity_summary(entity) -> dict:
    """Compact entity snapshot used by sheets, portraits, and turn order."""
    if entity is None:
        return {}
    label_fn = getattr(entity, "label", None)
    try:
        label = label_fn() if callable(label_fn) else (label_fn or getattr(entity, "name", None))
    except Exception:
        label = getattr(entity, "name", None) or getattr(entity, "entity_uid", "")
    hp = None
    max_hp = None
    try:
        hp = entity.hp() if callable(getattr(entity, "hp", None)) else getattr(entity, "hp", None)
    except Exception:
        hp = getattr(entity, "current_hp", None)
    try:
        max_hp = entity.max_hp() if callable(getattr(entity, "max_hp", None)) else getattr(entity, "max_hp", None)
    except Exception:
        max_hp = None
    token = None
    try:
        token = entity.token_image() if callable(getattr(entity, "token_image", None)) else None
    except Exception:
        token = None
    return {
        "uid": str(getattr(entity, "entity_uid", "") or ""),
        "name": getattr(entity, "name", None) or label,
        "label": label,
        "hp": hp,
        "max_hp": max_hp,
        "dead": bool(getattr(entity, "dead", lambda: False)() if callable(getattr(entity, "dead", None)) else getattr(entity, "dead", False)),
        "unconscious": bool(
            getattr(entity, "unconscious", lambda: False)()
            if callable(getattr(entity, "unconscious", None))
            else getattr(entity, "unconscious", False)
        ),
        "token": token,
        "group": getattr(entity, "group", None),
    }
