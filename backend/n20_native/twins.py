"""JSON twins for webapp routes that still render HTML."""

from __future__ import annotations

from flask import Blueprint, jsonify, request, session

from n20_native.auth import login_payload, revoke_token, bearer_token
from n20_native.events import HUB
from n20_native.jsonutil import entity_summary, jsonable

twins_bp = Blueprint("native_twins", __name__)


def _username():
    return session.get("username")


def _require():
    if not _username():
        return jsonify({"error": "unauthorized"}), 401
    return None


@twins_bp.route("/api/v1/health", methods=["GET"])
def health():
    return jsonify({"status": "ok", "service": "n20-native"})


@twins_bp.route("/api/v1", methods=["GET"])
@twins_bp.route("/api/v1/", methods=["GET"])
def api_index():
    from flask import current_app

    return jsonify(
        {
            "service": "n20-native",
            "version": "0.1.0",
            "routes": getattr(current_app, "n20_native_catalog", []),
        }
    )


@twins_bp.route("/api/v1/auth/login", methods=["POST"])
def api_login():
    payload = request.get_json(silent=True) or {}
    username = str(payload.get("username") or request.form.get("username") or "").lower()
    password = str(payload.get("password") or request.form.get("password") or "")
    if not username or not password:
        return jsonify({"error": "username and password are required"}), 400
    return login_payload(username, password)


@twins_bp.route("/api/v1/auth/logout", methods=["POST", "GET"])
def api_logout():
    revoke_token(bearer_token())
    session.pop("assigned_character_uid", None)
    session.pop("edit_mode", None)
    session["username"] = None
    return jsonify({"status": "ok"})


@twins_bp.route("/api/v1/session", methods=["GET"])
def api_session():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.helpers.runtime_state import get_current_game, get_title
    from webapp.blueprints.helpers.template_globals import entities_controlled_by

    game = get_current_game()
    username = _username()
    battle_map = game.get_map_for_user(username)
    pov = game.get_pov_entity_for_user(username)
    battle = game.get_current_battle()
    controlled = entities_controlled_by(username) or []
    return jsonify(
        {
            "username": username,
            "role": user_role(),
            "title": get_title(),
            "map": getattr(battle_map, "name", None),
            "pov": getattr(pov, "entity_uid", None) if pov else None,
            "controlled": [entity_summary(entity) for entity in controlled],
            "battle_in_progress": bool(battle),
            "edit_mode": bool(session.get("edit_mode")),
        }
    )


@twins_bp.route("/api/v1/character_selection", methods=["GET"])
def api_character_selection():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.character_selection import (
        collect_selectable_entries,
        load_character_selection_settings,
        partition_selectables,
        taken_selectable_uids,
    )
    from webapp.blueprints.helpers.pvp import pvp_team_config, pvp_team_counts
    from webapp.blueprints.helpers.runtime_state import get_game_session, get_index_data
    from webapp.blueprints.helpers.template_globals import entities_controlled_by

    selectable = collect_selectable_entries(get_index_data(), get_game_session())
    players, sidekicks = partition_selectables(selectable)
    return jsonify(
        {
            "already_assigned": [entity_summary(e) for e in (entities_controlled_by(_username()) or [])],
            "player_characters": jsonable(players),
            "sidekicks": jsonable(sidekicks),
            "taken": sorted(taken_selectable_uids(get_game_session())),
            "settings": load_character_selection_settings(get_game_session(), get_index_data()),
            "pvp": jsonable(pvp_team_config()),
            "pvp_counts": jsonable(pvp_team_counts()),
        }
    )


@twins_bp.route("/api/v1/select_character", methods=["POST"])
def api_select_character():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.auth import select_character

    payload = request.get_json(silent=True) or {}
    if payload:
        from werkzeug.datastructures import ImmutableMultiDict

        request.form = ImmutableMultiDict(  # type: ignore[misc]
            {
                "character": str(payload.get("character") or ""),
                "sidekick": str(payload.get("sidekick") or ""),
                "team": str(payload.get("team") or ""),
            }
        )
    return select_character()


def _serialize_action(action) -> dict:
    opts = {}
    try:
        opts = action.to_h() if callable(getattr(action, "to_h", None)) else {}
    except Exception:
        opts = {}
    label = None
    try:
        label = action.label() if callable(getattr(action, "label", None)) else None
    except Exception:
        label = getattr(action, "action_type", None)
    button = None
    try:
        button = action.button_label() if callable(getattr(action, "button_label", None)) else None
    except Exception:
        button = None
    can_knock = False
    checker = getattr(action, "can_knock_unconscious", None)
    if callable(checker):
        try:
            can_knock = bool(checker())
        except Exception:
            can_knock = False
    return {
        "class": action.__class__.__name__,
        "action_type": getattr(action, "action_type", None),
        "label": label,
        "button_label": button or label,
        "as_action": bool(getattr(action, "as_action", False)),
        "as_bonus_action": bool(getattr(action, "as_bonus_action", False)),
        "disabled": bool(getattr(action, "disabled", False)),
        "disabled_reason": getattr(action, "disabled_reason", None),
        "opts": jsonable(opts),
        "can_knock_unconscious": can_knock,
        "using": getattr(action, "using", None),
        "button_image": _action_button_image(action),
        "thrown": bool(getattr(action, "thrown", False)),
    }


def _action_button_image(action) -> str | None:
    getter = getattr(action, "button_image", None)
    if callable(getter):
        try:
            value = getter()
            if value:
                return str(value)
        except Exception:
            pass
    weapon_icon = getattr(action, "weapon_icon", None)
    if callable(weapon_icon):
        try:
            value = weapon_icon()
            if value:
                return str(value)
        except Exception:
            pass
    using = getattr(action, "using", None)
    if using:
        return str(using)
    action_type = getattr(action, "action_type", None)
    return str(action_type) if action_type else None


@twins_bp.route("/api/v1/actions", methods=["GET"])
def api_actions():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.action_bar import _action_template_context, resolve_actions_for_id
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.helpers.runtime_state import get_current_game
    from webapp.blueprints.helpers.template_globals import entity_owners

    entity_id = request.args.get("id")
    if not entity_id:
        return jsonify({"error": "No entity id provided"}), 400
    result = resolve_actions_for_id(entity_id, _username())
    status = result.get("status", 200)
    if status != 200:
        return jsonify({"error": result.get("error", "Request failed")}), status

    game = get_current_game()
    entity = game.get_entity_by_uid(entity_id)
    battle_map = game.get_map_for_user(_username())
    is_dm = "dm" in user_role()
    if entity:
        entity_map = game.get_map_for_entity(entity) or battle_map
        if not (is_dm or _username() in entity_owners(entity)):
            return jsonify({"error": "Forbidden"}), 403
        battle = game.get_current_battle()
        effective_battle = battle if (battle and entity in battle.entities) else None
        ctx = _action_template_context(entity, effective_battle, entity_map, is_dm, True)
    else:
        object_ = battle_map.object_by_uid(entity_id) if battle_map else None
        if not object_:
            return jsonify({"error": "Entity not found"}), 404
        ctx = _action_template_context(object_, game.get_current_battle(), battle_map, is_dm, False)

    def ser_list(actions):
        return [_serialize_action(action) for action in (actions or [])]

    spells = {}
    for level, rows in (ctx.get("castable_spells_by_level") or {}).items():
        spells[str(level)] = jsonable(rows)

    return jsonify(
        {
            "id": entity_id,
            "can_end_turn": ctx.get("can_end_turn"),
            "concentration": jsonable(ctx.get("concentration")),
            "interact_actions": ser_list(ctx.get("interact_actions")),
            "available_actions": ser_list(ctx.get("available_actions")),
            "common_actions": ser_list(ctx.get("common_actions")),
            "combat_actions": ser_list(ctx.get("combat_actions")),
            "castable_spells_by_level": spells,
            "usable_items": jsonable(ctx.get("usable_items")),
            "favorite_items": jsonable(ctx.get("favorite_items")),
            "has_melee_knockout": ctx.get("has_melee_knockout"),
            "legendary_phase": ctx.get("legendary_phase"),
            "legendary_actions_remaining": ctx.get("legendary_actions_remaining"),
            "instruction_available": ctx.get("instruction_available"),
            "is_merchant": ctx.get("is_merchant"),
            "entity": entity_summary(ctx.get("entity")),
        }
    )


@twins_bp.route("/api/v1/actions/batch", methods=["GET"])
def api_actions_batch():
    denied = _require()
    if denied:
        return denied
    ids_param = request.args.get("ids", "")
    entity_ids = [part.strip() for part in ids_param.split(",") if part.strip()]
    sections = []
    original_id = request.args.get("id")
    for entity_id in entity_ids:
        # Mutate query args for the nested serializer.
        request.args = request.args.copy()  # type: ignore[misc]
        try:
            request.args["id"] = entity_id  # type: ignore[index]
        except Exception:
            from werkzeug.datastructures import ImmutableMultiDict

            data = request.args.to_dict()
            data["id"] = entity_id
            request.args = ImmutableMultiDict(data)  # type: ignore[misc]
        response = api_actions()
        if isinstance(response, tuple):
            body, status = response[0], response[1]
            payload = body.get_json() if hasattr(body, "get_json") else {"error": "failed"}
            sections.append({"id": entity_id, "error": payload.get("error"), "status": status})
        else:
            sections.append(response.get_json())
    if original_id is not None:
        try:
            request.args["id"] = original_id  # type: ignore[index]
        except Exception:
            pass
    return jsonify({"sections": sections})


@twins_bp.route("/api/v1/turn", methods=["GET"])
def api_turn():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.helpers.runtime_state import get_current_game
    from webapp.blueprints.helpers.template_globals import controller_of

    game = get_current_game()
    battle = game.get_current_battle()
    if not battle:
        return jsonify({"battle": False})
    current = battle.current_turn()
    username = _username()
    can_act = "dm" in user_role() or (current and controller_of(current.entity_uid, username))
    resources = {}
    if current is not None:
        state = battle.entities.get(current) if hasattr(battle, "entities") else None
        if isinstance(state, dict):
            resources = {
                "action": state.get("action"),
                "bonus_action": state.get("bonus_action"),
                "reaction": state.get("reaction"),
                "movement": state.get("movement"),
            }
        else:
            resources = {
                "action": getattr(state, "action", None),
                "bonus_action": getattr(state, "bonus_action", None),
                "reaction": getattr(state, "reaction", None),
                "movement": getattr(state, "movement", None),
            }
    return jsonify(
        {
            "battle": True,
            "round": getattr(battle, "round", 0),
            "current": entity_summary(current),
            "can_act": bool(can_act),
            "resources": jsonable(resources),
        }
    )


@twins_bp.route("/api/v1/turn_order", methods=["GET"])
def api_turn_order():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle = game.get_current_battle()
    if not battle:
        return jsonify({"battle": False, "order": []})
    order = []
    for entity in getattr(battle, "combat_order", []) or []:
        row = entity_summary(entity)
        row["initiative"] = getattr(battle, "initiative", lambda _e: None)(entity) if callable(getattr(battle, "initiative", None)) else None
        try:
            row["initiative"] = battle.entities[entity].get("initiative") if isinstance(battle.entities.get(entity), dict) else row.get("initiative")
        except Exception:
            pass
        order.append(row)
    current = battle.current_turn() if hasattr(battle, "current_turn") else None
    return jsonify(
        {
            "battle": True,
            "round": getattr(battle, "round", 0),
            "current_turn_index": getattr(battle, "current_turn_index", 0),
            "current": entity_summary(current) if current else None,
            "order": order,
            "dm_ends_ai_turns": bool(game.dm_ends_ai_turns()) if hasattr(game, "dm_ends_ai_turns") else False,
            "ai_turn_delay": game.ai_turn_delay() if hasattr(game, "ai_turn_delay") else None,
        }
    )


@twins_bp.route("/api/v1/reaction", methods=["GET"])
def api_reaction_get():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    pending = game.waiting_for_reaction_input() if hasattr(game, "waiting_for_reaction_input") else None
    if not pending or not isinstance(pending, (list, tuple)) or len(pending) < 2:
        return jsonify({"pending": False})
    entity, handler = pending[0], pending[1]
    valid = pending[3] if len(pending) > 3 else []
    options = []
    for row in valid or []:
        if isinstance(row, (list, tuple)) and len(row) >= 2:
            uid, label = row[0], row[1]
            action = row[2] if len(row) > 2 else None
            options.append(
                {
                    "id": str(uid),
                    "label": str(label),
                    "action": _serialize_action(action) if action is not None else None,
                }
            )
    return jsonify(
        {
            "pending": True,
            "entity": entity_summary(entity),
            "reaction_type": getattr(handler, "reaction_type", None),
            "options": options,
        }
    )


@twins_bp.route("/api/v1/reaction", methods=["POST"])
def api_reaction_post():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.battle import handle_reaction

    payload = request.get_json(silent=True) or {}
    from werkzeug.datastructures import ImmutableMultiDict

    form = {
        "reaction": str(payload.get("reaction") or request.form.get("reaction") or ""),
    }
    if payload.get("path") is not None:
        import json

        path = payload.get("path")
        form["path"] = path if isinstance(path, str) else json.dumps(path)
    request.form = ImmutableMultiDict(form)  # type: ignore[misc]
    return handle_reaction()


@twins_bp.route("/api/v1/reaction_step", methods=["GET"])
def api_reaction_step():
    return api_reaction_get()


@twins_bp.route("/api/v1/info", methods=["GET"])
@twins_bp.route("/api/v1/sheet", methods=["GET"])
def api_sheet():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.helpers.npc_stat_block import (
        build_npc_stat_block,
        can_manage_npc_sheet,
        can_view_npc_stat_block,
        lookup_info_entity,
        _entity_is_npc,
    )
    from webapp.blueprints.helpers.runtime_state import get_game_session

    resolved, error = lookup_info_entity(request.args.get("id"))
    if error is not None:
        return error
    entity, battle = resolved
    role = user_role()
    username = _username()
    is_npc = _entity_is_npc(entity)
    view_stats = (not is_npc) or can_view_npc_stat_block(entity, role=role, username=username)
    manage = (not is_npc) or can_manage_npc_sheet(entity, role=role, username=username)
    inventory = []
    equipped = []
    try:
        inventory = entity.inventory_items(get_game_session()) or []
    except Exception:
        inventory = []
    try:
        equipped = list(getattr(entity, "equipped", None) or [])
    except Exception:
        equipped = []
    payload = {
        "entity": entity_summary(entity),
        "restricted": not view_stats,
        "can_manage_sheet": manage,
        "is_npc": is_npc,
        "npc_block": jsonable(build_npc_stat_block(entity)) if is_npc and view_stats else None,
        "inventory": jsonable(inventory),
        "equipped": jsonable(equipped),
        "battle": bool(battle),
    }
    try:
        payload["character"] = jsonable(
            {
                "race": entity.race() if callable(getattr(entity, "race", None)) else None,
                "classes": entity.class_and_level() if callable(getattr(entity, "class_and_level", None)) else None,
                "level": entity.level() if callable(getattr(entity, "level", None)) else None,
                "ability": getattr(entity, "ability_scores", None) or (entity.properties or {}).get("ability"),
                "ac": entity.armor_class() if callable(getattr(entity, "armor_class", None)) else None,
                "speed": entity.speed() if callable(getattr(entity, "speed", None)) else None,
            }
        )
    except Exception:
        payload["character"] = {}
    return jsonify(payload)


@twins_bp.route("/api/v1/spells", methods=["GET"])
def api_spells():
    denied = _require()
    if denied:
        return denied
    from natural20.utils.action_bar import build_spell_tab_groups
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entity_id = request.args.get("id")
    entity = battle_map.entity_by_uid(entity_id) if battle_map else None
    if entity is None:
        return jsonify({"error": "Entity not found"}), 404
    battle = game.get_current_battle()
    spells_by_level = entity.castable_spells_by_level(battle) if hasattr(entity, "castable_spells_by_level") else {}
    return jsonify(
        {
            "id": entity_id,
            "spells_by_level": jsonable(spells_by_level),
            "spell_tab_groups": jsonable(build_spell_tab_groups(entity, spells_by_level)),
        }
    )


@twins_bp.route("/api/v1/items", methods=["GET"])
def api_items():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game, get_game_session

    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entity_id = request.args.get("id")
    entity = battle_map.entity_by_uid(entity_id) if battle_map else None
    if entity is None:
        return jsonify({"error": "Entity not found"}), 404
    target_uid = request.args.get("opts[target]") or request.args.get("target")
    target_object = battle_map.entity_by_uid(target_uid) if battle_map and target_uid else None
    action_type = request.args.get("opts[object_action][]") or request.args.get("action_type")
    if action_type == "give":
        inventory = entity.inventory_items(get_game_session()) or []
        source_inventory = []
    else:
        inventory = target_object.inventory_items(get_game_session()) if target_object else []
        source_inventory = entity.inventory_items(get_game_session()) or []
    return jsonify(
        {
            "id": entity_id,
            "action_type": action_type,
            "inventory": jsonable(inventory),
            "source_inventory": jsonable(source_inventory),
        }
    )


@twins_bp.route("/api/v1/pickpocket_items", methods=["GET"])
def api_pickpocket_items():
    denied = _require()
    if denied:
        return denied
    from natural20.utils.pickpocket_items import pickpocketable_inventory_items
    from webapp.blueprints.helpers.runtime_state import get_current_game, get_game_session

    game = get_current_game()
    entity_id = request.args.get("id")
    entity = game.get_entity_by_uid(entity_id)
    if entity is None:
        return jsonify({"error": "Entity not found"}), 404
    target_uid = request.args.get("target") or request.args.get("opts[target]")
    target = game.get_entity_by_uid(target_uid) if target_uid else None
    if target is None:
        return jsonify({"error": "Target not found"}), 404
    inventory = pickpocketable_inventory_items(get_game_session(), target)
    return jsonify({"id": entity_id, "target": target_uid, "inventory": jsonable(inventory)})


@twins_bp.route("/api/v1/merchant", methods=["GET"])
def api_merchant():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.merchant import _buyer_allowed, _resolve_entities
    from webapp.blueprints.helpers.runtime_state import get_game_session, get_llm_handler
    from webapp.merchant_service import build_merchant_session, resolve_merchant_discount
    from natural20.utils.merchant import is_merchant

    merchant_uid = request.args.get("merchant_uid")
    buyer_uid = request.args.get("buyer_uid")
    if not merchant_uid or not buyer_uid:
        return jsonify({"error": "merchant_uid and buyer_uid are required"}), 400
    game, merchant, buyer = _resolve_entities(merchant_uid, buyer_uid)
    if merchant is None or buyer is None:
        return jsonify({"error": "Entity not found"}), 404
    if not is_merchant(merchant):
        return jsonify({"error": "Entity is not a merchant"}), 400
    if not _buyer_allowed(buyer):
        return jsonify({"error": "You cannot trade with this character"}), 403
    pricing = resolve_merchant_discount(
        merchant,
        buyer,
        memory_store=getattr(game, "npc_memory_store", None),
        llm_handler=get_llm_handler(),
    )
    trade = build_merchant_session(
        get_game_session(),
        merchant,
        buyer,
        discount_percent=float(pricing.get("discount_percent") or 0.0),
        pricing_note=str(pricing.get("reason") or "").strip(),
    )
    return jsonify(jsonable(trade))


@twins_bp.route("/api/v1/tracks", methods=["GET"])
def api_tracks():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game, get_othermaps
    from webapp.blueprints.helpers.runtime_state import get_index_data

    index_data = get_index_data() or {}
    tracks = []
    for track in index_data.get("soundtracks") or []:
        tracks.append({"id": track.get("name"), "url": track.get("file"), "name": track.get("name")})
    current = get_current_game().current_soundtrack
    return jsonify(
        {
            "tracks": tracks,
            "current": current.get("name") if isinstance(current, dict) else None,
            "maps": jsonable(get_othermaps()),
        }
    )


@twins_bp.route("/api/v1/equipment", methods=["GET"])
def api_equipment():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entity_id = request.args.get("id")
    entity = battle_map.entity_by_uid(entity_id) if battle_map else None
    if entity is None:
        entity = game.get_entity_by_uid(entity_id)
    if not entity:
        return jsonify({"error": "Entity not found"}), 404
    equipped = []
    try:
        equipped = list(getattr(entity, "equipped", None) or entity.properties.get("equipped") or [])
    except Exception:
        equipped = []
    return jsonify({"id": entity_id, "equipped": jsonable(equipped), "entity": entity_summary(entity)})


@twins_bp.route("/api/v1/item_card", methods=["GET"])
def api_item_card():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    entity_id = request.args.get("id")
    item_name = request.args.get("item")
    container_name = (request.args.get("container") or "").strip() or None
    if not entity_id or not item_name:
        return jsonify({"error": "Missing required id or item"}), 400
    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entity = battle_map.entity_by_uid(entity_id) if battle_map is not None else None
    if entity is None:
        entity = game.get_entity_by_uid(entity_id)
    if not entity:
        return jsonify({"error": "Entity not found"}), 404
    card = entity.item_card(item_name, container_name=container_name)
    if not card:
        return jsonify({"error": "Item not found"}), 404
    return jsonify({"item": jsonable(card)})


@twins_bp.route("/api/v1/usable_items", methods=["GET"])
def api_usable_items():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entity_id = request.args.get("id")
    entity = battle_map.entity_by_uid(entity_id) if battle_map is not None else None
    if entity is None:
        entity = game.get_entity_by_uid(entity_id)
    if not entity:
        return jsonify({"error": f"Entity with id {entity_id} not found"}), 404
    items = entity.usable_items() if hasattr(entity, "usable_items") else []
    items = sorted(items or [], key=lambda item: item.get("name") or "")
    return jsonify({"id": entity_id, "usable_items": jsonable(items)})


@twins_bp.route("/api/v1/portraits", methods=["GET"])
def api_portraits():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.helpers.runtime_state import get_current_game
    from webapp.pov_utils import build_portrait_render_context

    ctx = build_portrait_render_context(get_current_game(), _username(), user_role())
    portraits = []
    for entity in ctx.get("pov_entities") or []:
        portraits.append(entity_summary(entity))
    current = ctx.get("current_pov_entity")
    return jsonify(
        {
            "viewer_is_dm": ctx.get("viewer_is_dm"),
            "current": entity_summary(current) if current else None,
            "portraits": portraits,
            "sidekick_follow": jsonable(ctx.get("sidekick_follow")),
        }
    )


@twins_bp.route("/api/v1/character_builder", methods=["GET"])
def api_character_builder():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.character import _character_builder_view_context

    ctx = _character_builder_view_context(edit_mode=False, cancel_url="/")
    return jsonify(jsonable(ctx))


@twins_bp.route("/api/v1/character_editor/<character_name>", methods=["GET"])
def api_character_editor(character_name):
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.character_builder_utils import (
        _can_edit_character,
        _resolve_character_yaml_path,
    )
    import yaml
    from webapp.blueprints.character import _character_builder_view_context
    from natural20.utils.character_profile import extract_profile
    from webapp.blueprints.helpers.runtime_state import get_game_session

    if not _can_edit_character(character_name):
        return jsonify({"error": "Forbidden"}), 403
    yml_path = _resolve_character_yaml_path(character_name)
    if not yml_path:
        return jsonify({"error": "Character not found"}), 404
    with open(yml_path, "r", encoding="utf-8") as fh:
        pc = yaml.safe_load(fh) or {}
    ctx = _character_builder_view_context(edit_mode=True, edit_character=jsonable(pc), editing_character=character_name)
    ctx["character_yaml"] = jsonable(pc)
    try:
        ctx["profile"] = jsonable(extract_profile(pc))
    except Exception:
        ctx["profile"] = {}
    ctx["races"] = jsonable(get_game_session().load_races())
    return jsonify(jsonable(ctx))


@twins_bp.route("/api/v1/maps", methods=["GET"])
def api_maps():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    maps = []
    for name, battle_map in (getattr(game, "maps", None) or {}).items():
        maps.append({"name": name, "size": [getattr(battle_map, "width", None), getattr(battle_map, "height", None)]})
    current = game.get_map_for_user(_username())
    return jsonify({"maps": maps, "current": getattr(current, "name", None)})


@twins_bp.route("/api/v1/events", methods=["GET"])
def api_events():
    denied = _require()
    if denied:
        return denied
    after = request.args.get("after", "0")
    try:
        after_seq = int(after)
    except (TypeError, ValueError):
        after_seq = 0
    return jsonify(HUB.since(after_seq))


@twins_bp.route("/api/v1/admin/saves_ui", methods=["GET"])
def api_saves_ui():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.auth_utils import user_role
    from webapp.blueprints.dm import admin_saves

    if "dm" not in user_role():
        return jsonify({"error": "Forbidden"}), 403
    return admin_saves()


@twins_bp.route("/api/v1/admin/users_ui", methods=["GET"])
def api_users_ui():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.dm import admin_users

    return admin_users()


@twins_bp.route("/api/v1/legendary", methods=["GET"])
def api_legendary():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle = game.get_current_battle()
    phase = getattr(battle, "legendary_phase", None) if battle else None
    entity = None
    remaining = 0
    if phase:
        entity = game.get_entity_by_uid(phase) if isinstance(phase, str) else phase
        try:
            remaining = entity.total_legendary_actions(battle) if entity is not None else 0
        except Exception:
            remaining = 0
    return jsonify(
        {
            "pending": bool(phase),
            "entity": entity_summary(entity) if entity is not None else None,
            "remaining": remaining,
        }
    )


@twins_bp.route("/api/v1/bardic_inspiration", methods=["GET"])
def api_bardic_get():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    waiting = getattr(get_current_game(), "waiting_for_bardic_inspiration", None)
    if not waiting:
        return jsonify({"pending": False})
    entity = waiting[0] if isinstance(waiting, (list, tuple)) else None
    actor = getattr(entity, "entity", entity)
    return jsonify({"pending": True, "entity": entity_summary(actor)})


@twins_bp.route("/api/v1/events/stream", methods=["GET"])
def api_events_stream():
    denied = _require()
    if denied:
        return denied
    import json
    import time

    from flask import Response, stream_with_context

    after = request.args.get("after", "0")
    try:
        after_seq = int(after)
    except (TypeError, ValueError):
        after_seq = 0

    @stream_with_context
    def generate():
        cursor = after_seq
        idle = 0
        while idle < 600:
            payload = HUB.since(cursor)
            cursor = payload.get("next") or cursor
            if payload.get("events"):
                idle = 0
                yield f"data: {json.dumps(payload)}\n\n"
            else:
                idle += 1
                yield ": keepalive\n\n"
            time.sleep(0.25)

    return Response(generate(), mimetype="text/event-stream")


@twins_bp.route("/api/v1/combatants", methods=["GET"])
def api_combatants():
    denied = _require()
    if denied:
        return denied
    from webapp.blueprints.helpers.runtime_state import get_current_game

    game = get_current_game()
    battle_map = game.get_map_for_user(_username())
    entities = []
    if battle_map is not None:
        for entity in getattr(battle_map, "entities", []) or []:
            entities.append(entity_summary(entity))
    return jsonify({"entities": entities})
