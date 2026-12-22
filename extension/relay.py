"""Relay new, explicitly supplied JSONL chat turns over a paired local session."""

import argparse
import getpass
import http.client
import json
import os
import re
import sys
import uuid


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--provider",
        default="CLI",
        choices=[
            "CLI",
            "Claude Code",
            "Codex",
            "Antigravity",
            "Gemini",
            "LM Studio",
        ],
    )
    args = parser.parse_args()
    code = os.environ.pop("AION_LIVE_CODE", "") or getpass.getpass(
        "Aion pairing code: "
    )
    if not re.fullmatch(r"\d{1,5}\.[a-zA-Z0-9_-]{43}", code):
        raise SystemExit("Use the pairing code shown under Sources > Live capture.")
    port, key = code.split(".")
    thread = uuid.uuid4().hex
    messages = []
    if sys.stdin.isatty():
        print("Enter one JSON turn per line. End the input to stop.", file=sys.stderr)
    for line in sys.stdin.buffer:
        if not line.strip():
            continue
        try:
            item = json.loads(line)
            role = item.get("role")
            text = item.get("text", item.get("content"))
            if (
                role not in {"assistant", "user"}
                or not isinstance(text, str)
                or not text.strip()
            ):
                raise ValueError
        except (ValueError, TypeError, AttributeError):
            raise SystemExit(
                "Expected JSON with role user or assistant and text."
            ) from None
        messages.append({"role": role, "text": text})
        data = json.dumps(
            {"provider": args.provider, "thread": thread, "messages": messages},
            ensure_ascii=False,
        ).encode()
        client = http.client.HTTPConnection("127.0.0.1", int(port), timeout=10)
        try:
            client.request(
                "POST",
                "/turns",
                data,
                {
                    "Authorization": "Bearer " + key,
                    "Content-Type": "application/json",
                },
            )
            status = client.getresponse().status
            if status != 204:
                raise SystemExit(
                    f"Aion did not accept this turn ({status}). Check the receiver."
                )
        except (OSError, http.client.HTTPException):
            raise SystemExit(
                "Receiver unavailable. Check the local pairing code."
            ) from None
        finally:
            client.close()
    print(f"{len(messages)} turns sent.", file=sys.stderr)


if __name__ == "__main__":
    main()
