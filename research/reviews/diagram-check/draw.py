"""Render each generated subdiagram from the very same expression used by check.py."""

from pathlib import Path
import json
from check import parse

ROOT = Path(__file__).resolve().parent


def draw(tree, actions):
    lines = ["flowchart TD", "  start([Start])", "  stop([End])"]

    def render(node, sources):
        if isinstance(node, str):
            name = "n" + str(len(lines))
            if node.isdecimal():
                title = actions[node].replace('"', "#quot;")
                lines.append(f'  {name}["{node} · {title}"]')
            else:
                lines.append(f'  {name}[["{node}"]]')
            for previous in sources:
                lines.append(f"  {previous} --> {name}")
            return [name]
        kind, *parts = node
        if kind == "sequence":
            for part in parts:
                sources = render(part, sources)
            return sources
        if kind == "|":
            return [v for part in parts for v in render(part, sources)]
        connector = "n" + str(len(lines))
        lines.append(f"  {connector}(( ))")
        for previous in sources:
            lines.append(f"  {previous} --> {connector}")
        exits = render(parts[0], [connector])
        if kind in "*+":
            for last in exits:
                lines.append(f"  {last} -->|repeat| {connector}")
        if kind in "*?":
            exits.append(connector)
        return exits

    for tail in render(tree, ["start"]):
        lines.append(f"  {tail} --> stop")
    return "\n".join(lines)


def page(case, info):
    d = ROOT / "models" / case
    m = json.loads((d / "model.json").read_text())
    events = json.loads((d / "events.json").read_text())
    link = info["url"].split("/pull/")[0] + "/blob/" + info["head"] + "/" + info["file"]
    parts = [
        f"# {m['title']}",
        f"[Pull request]({info['url']}) · [Head source]({link}) · [Machine input](model.json) · [Results](../../README.md)",
        m["scope"],
        "A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.",
    ]
    if m.get("observations"):
        parts.extend(m["observations"])
    for name, expr in [("Test path", m["diagram"]), *m["phases"].items()]:
        parts.extend(
            [
                "## " + name,
                "`" + expr + "`",
                "```mermaid\n" + draw(parse(expr), m["actions"]) + "\n```",
            ]
        )
    parts += ["## Anchors", "| ID | Label | Source |", "|---:|---|---|"]
    for event in events:
        n = str(event["id"])
        if n in m["actions"]:
            label = m["actions"][n].replace("|", "&#124;")
            line = event["line"]
            parts.append(f"| {n} | {label} | [{event['function']} · L{line}]({link}#L{line}) |")
    return (
        "\n\n".join(parts[: -len(m["actions"]) - 2])
        + "\n\n"
        + "\n".join(parts[-len(m["actions"]) - 2 :])
        + "\n"
    )


if __name__ == "__main__":
    for key, item in json.loads((ROOT / "cases.json").read_text()).items():
        (ROOT / "models" / key / "README.md").write_text(page(key, item))
