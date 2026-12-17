"""Print a ready-to-merge desktop MCP entry. Does not edit client configuration."""

import argparse
import json
import sys
from importlib.util import find_spec
from pathlib import Path

from aion_memory.shared import ASSISTANTS


def main() -> None:
    if find_spec("aion_memory") is None:
        raise SystemExit("Install the bridge in this Python environment before generating config.")
    parser = argparse.ArgumentParser(
        description="Print a ready-to-merge desktop MCP entry for Aion Memory."
    )
    parser.add_argument(
        "vault",
        nargs="?",
        help="Optional path to the Obsidian vault or shared AI Memory folder.",
    )
    parser.add_argument(
        "--assistant",
        choices=ASSISTANTS,
        help="Enable shared Aion mode and set AION_ASSISTANT.",
    )
    args = parser.parse_args()
    root = (
        Path(args.vault) if args.vault is not None else Path(__file__).resolve().parents[1] / "vault"
    )
    root = root.expanduser().resolve()
    if not root.is_dir():
        raise SystemExit(f"Vault directory not found: {root}")
    env = {"OBSIDIAN_VAULT_PATH": str(root)}
    if args.assistant is not None:
        env["AION_ASSISTANT"] = args.assistant
    config = {
        "mcpServers": {
            "aion-memory": {
                "command": sys.executable,
                "args": ["-m", "aion_memory"],
                "env": env,
            }
        }
    }
    print(json.dumps(config, indent=2))


if __name__ == "__main__":
    main()
