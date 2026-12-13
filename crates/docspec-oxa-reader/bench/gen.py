"""Generate a large oxa.dev JSON document for the reader benchmark.

Usage: python3 gen.py SECTIONS (first|sorted) (long|short) OUTPUT

`first` writes `type` before every other key; `sorted` sorts keys, like `jq -S`.
`long` gives each paragraph about 170 characters of text, `short` about 12.
"""
import json
import sys

sections = int(sys.argv[1])
sort = sys.argv[2] == "sorted"
body = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. " * 3 if sys.argv[3] == "long" else "Lorem ipsum."
with open(sys.argv[4], "w") as out:
    out.write('{"children":[' if sort else '{"type":"Document","children":[')
    for i in range(sections):
        nodes = [
            {"type": "Heading", "level": 2, "children": [{"type": "Text", "value": f"Section {i}"}]},
            {"type": "Paragraph", "children": [
                {"type": "Text", "value": body},
                {"type": "Strong", "children": [{"type": "Text", "value": "bold"}]},
                {"type": "Text", "value": " tail."},
            ]},
        ]
        for j, node in enumerate(nodes):
            if i or j:
                out.write(",")
            out.write(json.dumps(node, sort_keys=sort, separators=(",", ":")))
    out.write('],"type":"Document"}' if sort else "]}")
