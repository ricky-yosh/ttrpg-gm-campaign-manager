"""Validate the JSON Schema 2020-12 subset used in the service journeys."""

import re


TYPES = {"string": str, "array": list, "object": dict, "integer": int, "boolean": bool, "null": type(None)}
KEYS = {"$schema", "description", "default", "type", "enum", "const", "anyOf", "oneOf", "if", "then",
        "else", "required", "dependentRequired", "properties", "additionalProperties", "items",
        "minLength", "maxLength", "minItems", "maxItems", "minimum", "maximum", "pattern"}


def valid(spec, value):
    # New keywords require deliberate support before this suite can claim a match.
    assert not (spec.keys() - KEYS), spec.keys() - KEYS
    if "type" in spec and type(value) is not TYPES[spec["type"]]:
        return False
    if "enum" in spec and value not in spec["enum"]:
        return False
    if "const" in spec and value != spec["const"]:
        return False
    if "anyOf" in spec and not any(valid(option, value) for option in spec["anyOf"]):
        return False
    if "oneOf" in spec and sum(valid(option, value) for option in spec["oneOf"]) != 1:
        return False
    if "if" in spec:
        branch = "then" if valid(spec["if"], value) else "else"
        if not valid(spec.get(branch, {}), value):
            return False
    if isinstance(value, dict):
        if set(spec.get("required", [])) - value.keys():
            return False
        for key, required in spec.get("dependentRequired", {}).items():
            if key in value and set(required) - value.keys():
                return False
        for key, member in value.items():
            field = spec.get("properties", {}).get(key, spec.get("additionalProperties", {}))
            if field is False or not valid(field, member):
                return False
    if isinstance(value, str):
        return (spec.get("minLength", 0) <= len(value) <= spec.get("maxLength", len(value))
                and re.search(spec.get("pattern", ""), value) is not None)
    if isinstance(value, list):
        return (spec.get("minItems", 0) <= len(value) <= spec.get("maxItems", len(value))
                and all(valid(spec.get("items", {}), item) for item in value))
    if type(value) is int:
        return spec.get("minimum", value) <= value <= spec.get("maximum", value)
    return True
