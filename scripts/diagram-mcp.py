"""One-shot stdio client for the Subspace diagram tools."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def request(proc, method, params, number=None):
    message = {"jsonrpc": "2.0", "method": method, "params": params}
    if number is not None:
        message["id"] = number
    print(json.dumps(message), file=proc.stdin, flush=True)
    if number is None:
        return
    for line in proc.stdout:
        reply = json.loads(line)
        if reply.get("id") == number:
            if "error" in reply:
                raise SystemExit(reply["error"]["message"])
            return reply["result"]
    raise SystemExit(f"Server closed before replying to {method}")


def run(tool, argument):
    default = Path(__file__).resolve().parents[1] / "target/debug/subspace-flow"
    binary = os.environ.get("DIAGRAM_MCP_BIN", default)
    with subprocess.Popen([binary, "mcp"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as proc:
        request(proc, "initialize", {
            "protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "diagram-mcp", "version": "1"},
        }, 1)
        request(proc, "notifications/initialized", {})
        if tool == "list":
            tools = request(proc, "tools/list", {}, 2)["tools"]
            if not argument:
                return "\n".join(f"{t['name']}: {t['description']}" for t in tools)
            for item in tools:
                if item["name"] == argument:
                    return json.dumps(item, indent=2, ensure_ascii=False)
            raise SystemExit(f"Unknown tool: {argument}")
        if argument == "@-":
            argument = sys.stdin.read()
        elif argument and argument.startswith("@"):
            argument = Path(argument[1:]).read_text()
        result = request(proc, "tools/call", {
            "name": tool, "arguments": json.loads(argument or "{}")
        }, 2)
        text = "\n".join(b["text"] for b in result["content"] if b["type"] == "text")
        if result.get("isError"):
            raise SystemExit(text)
        return text


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tool", help="list or tool name")
    parser.add_argument("argument", nargs="?", help="tool name for list, JSON, @file.json or @-")
    args = parser.parse_args()
    try:
        print(run(args.tool, args.argument))
    except (OSError, ValueError) as error:
        parser.error(str(error))
