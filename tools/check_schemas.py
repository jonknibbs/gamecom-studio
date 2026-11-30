"""Check the project-file schemas in schemas/.

Needs the jsonschema package (pip install jsonschema). The compiler will do the real
validation (and cross-reference checks) in Rust; this keeps the schemas honest until then.

  1. every schema is valid draft 2020-12;
  2. every file in schemas/examples/ validates against the schema its "format" names;
  3. a set of broken copies of those files is rejected.
"""

import copy
import json
import pathlib
import sys

import jsonschema
from referencing import Registry, Resource

ROOT = pathlib.Path(__file__).resolve().parent.parent / "schemas"
FORMATS = {
    "gcs-project": "project.schema.json",
    "gcs-scene": "scene.schema.json",
    "gcs-sprite": "sprite.schema.json",
    "gcs-background": "background.schema.json",
    "gcs-script": "script.schema.json",
}


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


schemas = {p.name: load(p) for p in ROOT.glob("*.schema.json")}
registry = Registry().with_resources(
    (s["$id"], Resource.from_contents(s)) for s in schemas.values()
)
Validator = jsonschema.Draft202012Validator
failures = 0

for name, schema in sorted(schemas.items()):
    Validator.check_schema(schema)


def errors(doc):
    schema = schemas[FORMATS[doc["format"]]]
    return list(Validator(schema, registry=registry).iter_errors(doc))


examples = {}
for path in sorted(ROOT.glob("examples/**/*.json")):
    doc = load(path)
    rel = path.relative_to(ROOT).as_posix()
    examples[rel] = doc
    errs = errors(doc)
    if errs:
        failures += 1
        print(f"FAIL {rel}")
        for e in errs[:5]:
            print(f"    at /{'/'.join(map(str, e.absolute_path))}: {e.message[:200]}")
    else:
        print(f"ok   {rel}")


def mutate(rel, change):
    doc = copy.deepcopy(examples["examples/two-rooms/" + rel])
    change(doc)
    return doc


def house_script(doc):
    return doc["actors"]["a_old_man"]["scripts"]["interact"]


BROKEN = {
    "unknown event type": mutate(
        "scenes/house.json", lambda d: house_script(d).append({"id": "x", "type": "actor.fly"})
    ),
    "event missing a field": mutate(
        "scenes/house.json", lambda d: house_script(d).append({"id": "x", "type": "var.set", "var": "v_coins"})
    ),
    "event with a stray field": mutate(
        "scenes/house.json", lambda d: house_script(d).append({"id": "x", "type": "control.wait", "ticks": 5, "frames": 5})
    ),
    "argument-free event with an argument": mutate(
        "scenes/house.json", lambda d: house_script(d).append({"id": "x", "type": "save.save", "slot": 1})
    ),
    "face with direction and towards": mutate(
        "scenes/house.json", lambda d: house_script(d)[0].update(direction="up")
    ),
    "unary op with two args": mutate(
        "scenes/house.json", lambda d: house_script(d).append(
            {"id": "x", "type": "var.set", "var": "v_coins", "value": {"op": "neg", "args": [1, 2]}}
        )
    ),
    "number out of 16-bit range": mutate(
        "scenes/house.json", lambda d: house_script(d).append({"id": "x", "type": "var.set", "var": "v_coins", "value": 40000})
    ),
    "touch region off the grid": mutate(
        "scenes/garden.json", lambda d: d["touchRegions"]["tr_well"].update(col=13)
    ),
    "fifth actor variable": mutate(
        "scenes/house.json", lambda d: d["actors"]["a_old_man"].update(
            variables={f"av{i}": {"name": f"v{i}"} for i in range(5)}
        )
    ),
    "bad collision character": mutate(
        "scenes/house.json", lambda d: d["collision"].__setitem__(0, "#########x###############")
    ),
    "flag with a range": mutate(
        "project.json", lambda d: d["variables"]["v_has_key"].update(min=0, max=1)
    ),
    "number with min but no max": mutate(
        "project.json", lambda d: d["variables"]["v_answer"].update(min=0)
    ),
    "flag with a number initial": mutate(
        "project.json", lambda d: d["variables"]["v_has_key"].update(initial=3)
    ),
    "variable name with a space": mutate(
        "project.json", lambda d: d["variables"]["v_coins"].update(name="gold coins")
    ),
    "cart name too long": mutate("project.json", lambda d: d["cart"].update(name="TWO ROOMS!")),
    "lower-case program id": mutate("project.json", lambda d: d["cart"].update(programId="7a01")),
    "facing all plus side": mutate(
        "sprites/torch.json", lambda d: d["animations"]["burn"]["facings"].update(
            side=d["animations"]["burn"]["facings"]["all"]
        )
    ),
    "left without side": mutate(
        "sprites/old_man.json", lambda d: d["animations"]["idle"]["facings"].pop("side")
    ),
    "down without up": mutate(
        "sprites/hero.json", lambda d: d["animations"]["idle"]["facings"].pop("up")
    ),
    "then on a looping animation": mutate(
        "sprites/hero.json", lambda d: d["animations"]["walk"].update(then="idle")
    ),
    "frame with rect and sourceFrame": mutate(
        "sprites/hero.json", lambda d: d["animations"]["idle"]["facings"]["down"][0].update(
            rect={"x": 0, "y": 0, "w": 16, "h": 24}
        )
    ),
    "frame duration 0": mutate(
        "sprites/torch.json", lambda d: d["animations"]["burn"]["facings"]["all"][0].update(duration=0)
    ),
    "flash without ticks": mutate(
        "sprites/hero.json", lambda d: d["animations"]["hurt"]["facings"]["all"][0]["events"][0]["effect"].pop("ticks")
    ),
    "five script params": mutate(
        "scripts/give_coins.json", lambda d: d["params"].extend({"id": f"p{i}", "name": f"p{i}"} for i in range(4))
    ),
    "path escaping the project": mutate("backgrounds/house.json", lambda d: d.update(source="../house.png")),
}

for label, doc in BROKEN.items():
    if errors(doc):
        print(f"ok   rejected: {label}")
    else:
        failures += 1
        print(f"FAIL accepted: {label}")

print(f"{len(examples)} examples, {len(BROKEN)} broken copies, {failures} failures")
sys.exit(1 if failures else 0)
