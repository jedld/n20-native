#!/bin/sh
# Launch the native REST backend (Bevy client talks to this process).
NATIVE_ROOT="$(cd "$(dirname "$0")" && pwd)"
ENGINE_ROOT="$(cd "$NATIVE_ROOT/.." && pwd)"
WEBAPP_ROOT="$ENGINE_ROOT/n20-webapp"

if [ -f "$WEBAPP_ROOT/webapp/.env" ]; then
    set -a
    . "$WEBAPP_ROOT/webapp/.env"
    set +a
fi

EDIT_MODE=0
RESET_SAVES=0
NEW_CAMPAIGN=0
CAMPAIGN_ARG=""
for arg in "$@"; do
    case "$arg" in
        --edit)  EDIT_MODE=1 ;;
        --reset) RESET_SAVES=1 ;;
        --new)   NEW_CAMPAIGN=1 ;;
        *)
            if [ -z "$CAMPAIGN_ARG" ]; then
                CAMPAIGN_ARG="$arg"
            fi
            ;;
    esac
done

export N20_CAMPAIGNS_DIR="${N20_CAMPAIGNS_DIR:-$ENGINE_ROOT/user_levels}"
export N20_EDIT_MODE="$EDIT_MODE"
export N20_RESET_SAVES="$RESET_SAVES"
export N20_NATIVE=1

if [ -n "$CAMPAIGN_ARG" ]; then
  TEMPLATE_DIR="$CAMPAIGN_ARG"
else
  TEMPLATE_DIR="${TEMPLATE_DIR:-dnd_pvp}"
fi

case "$TEMPLATE_DIR" in
  /*) ;;
  *)
    TEMPLATE_DIR="${TEMPLATE_DIR%/}"
    if [ -f "$N20_CAMPAIGNS_DIR/$TEMPLATE_DIR/index.json" ]; then
      TEMPLATE_DIR="$(cd "$N20_CAMPAIGNS_DIR/$TEMPLATE_DIR" && pwd)"
    elif [ -f "$ENGINE_ROOT/$TEMPLATE_DIR/index.json" ]; then
      TEMPLATE_DIR="$(cd "$ENGINE_ROOT/$TEMPLATE_DIR" && pwd)"
    elif [ -f "$ENGINE_ROOT/templates/index.json" ] && [ "$TEMPLATE_DIR" = "templates" ]; then
      TEMPLATE_DIR="$(cd "$ENGINE_ROOT/templates" && pwd)"
    fi
    ;;
esac
export TEMPLATE_DIR="$TEMPLATE_DIR"

PORT="${FLASK_RUN_PORT:-${PORT:-5002}}"
export FLASK_RUN_PORT="$PORT"
export FLASK_RUN_HOST="${FLASK_RUN_HOST:-0.0.0.0}"
export FLASK_DEBUG=0
export SAVE_DIR="${SAVE_DIR:-$NATIVE_ROOT/saves}"

N20_PYTHON="${N20_PYTHON:-python}"
export PYTHONPATH="$ENGINE_ROOT:$WEBAPP_ROOT:$WEBAPP_ROOT/webapp:$NATIVE_ROOT/backend${PYTHONPATH:+:$PYTHONPATH}"

if [ "$NEW_CAMPAIGN" = "1" ]; then
  if [ -z "$CAMPAIGN_ARG" ]; then
    echo "--new needs a campaign directory or slug" >&2
    exit 2
  fi
  "$N20_PYTHON" -m natural20.campaign_scaffold --if-missing "$TEMPLATE_DIR" || exit 1
fi

cd "$NATIVE_ROOT" || exit 1
exec "$N20_PYTHON" -m n20_native
