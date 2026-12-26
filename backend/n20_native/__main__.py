"""Run the native REST server: `python -m n20_native`."""

from __future__ import annotations

import os

from n20_native.app import create_app


def main():
    app, socketio = create_app()
    host = os.environ.get("FLASK_RUN_HOST", "0.0.0.0")
    try:
        port = int(os.environ.get("FLASK_RUN_PORT") or os.environ.get("PORT") or 5002)
    except (TypeError, ValueError):
        port = 5002
    socketio.run(
        app,
        debug=False,
        host=host,
        port=port,
        allow_unsafe_werkzeug=True,
        use_reloader=False,
        log_output=True,
    )


if __name__ == "__main__":
    main()
