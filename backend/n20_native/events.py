"""In-process event queue mirroring Socket.IO `message` payloads."""

from __future__ import annotations

import threading
import time
from collections import deque
from typing import Any, Deque, Dict, List


class EventHub:
    """Append-only event log native clients poll (or later stream)."""

    def __init__(self, maxlen: int = 2000):
        self._lock = threading.Lock()
        self._seq = 0
        self._events: Deque[Dict[str, Any]] = deque(maxlen=maxlen)

    def publish(self, event: str, payload: Any) -> Dict[str, Any]:
        with self._lock:
            self._seq += 1
            item = {
                "seq": self._seq,
                "event": event,
                "payload": payload,
                "ts": time.time(),
            }
            self._events.append(item)
            return item

    def since(self, after: int = 0) -> Dict[str, Any]:
        with self._lock:
            items = [event for event in self._events if event["seq"] > after]
            next_seq = self._seq
        return {"events": items, "next": next_seq}


HUB = EventHub()


def install_socket_tap(socketio) -> None:
    """Mirror every Socket.IO emit into the native event hub."""
    original = socketio.emit

    def tapped(event, *args, **kwargs):
        payload = args[0] if args else kwargs.get("data")
        try:
            HUB.publish(str(event), payload)
        except Exception:
            pass
        return original(event, *args, **kwargs)

    socketio.emit = tapped
