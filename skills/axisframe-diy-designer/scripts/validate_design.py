#!/usr/bin/env python3
"""Validate an AxisFrame DIY concept plan against stock and topology rules."""

from __future__ import annotations

import argparse
import json
import math
import re
import sys
from collections import defaultdict, deque
from pathlib import Path
from typing import Any


SHAFT_DIAMETERS = {6, 8, 10, 12, 15, 16, 20}
CROSS_DIAMETERS = {5, 6, 8, 10, 12, 14, 15, 16, 17, 18, 20}
T_DIAMETERS = {8, 10, 12, 15}
SWIVEL_DIAMETERS = {8, 10, 12, 15}
PARALLEL_PITCHES = {
    6: {10, 15, 20, 25},
    8: {15, 20, 25, 30},
    10: {15, 20, 25, 30},
    12: {15, 20, 25, 30},
}
ROUND_BASES = {8: 39, 10: 49, 12: 52}
SK_DIAMETERS = {"SK8": 8, "SK10": 10, "SK12": 12, "SK13": 13, "SK16": 16}
LIMITERS = {
    (3, 8): 16,
    (4, 8): 18,
    (5, 8): 20,
    (5, 10): 22,
    (6, 8): 20,
    (6, 10): 20,
    (8, 8): 25,
    (8, 10): 25,
    (8, 12): 25,
    (8, 15): 25,
    (10, 8): 30,
    (10, 10): 30,
    (10, 12): 30,
    (10, 15): 35,
    (12, 8): 30,
    (12, 10): 30,
    (12, 12): 30,
    (12, 15): 35,
}
AXIS_DIRECTIONS = {
    "x": (1.0, 0.0, 0.0),
    "y": (0.0, 1.0, 0.0),
    "z": (0.0, 0.0, 1.0),
}
ANGLE_MATCH_TOLERANCE_DEG = 0.5


class Report:
    def __init__(self) -> None:
        self.errors: list[str] = []
        self.warnings: list[str] = []

    def error(self, message: str) -> None:
        self.errors.append(message)

    def warning(self, message: str) -> None:
        self.warnings.append(message)


def finite_positive(value: Any) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value) and value > 0


def finite_number(value: Any) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)


def normalized_direction(value: Any) -> tuple[float, float, float] | None:
    if not isinstance(value, list) or len(value) != 3 or not all(finite_number(item) for item in value):
        return None
    magnitude = math.sqrt(sum(float(item) ** 2 for item in value))
    if magnitude <= 1e-9:
        return None
    return tuple(float(item) / magnitude for item in value)


def rotate_xyz(
    vector: tuple[float, float, float],
    rotation_deg: dict[str, float],
) -> tuple[float, float, float]:
    rx, ry, rz = (math.radians(rotation_deg[key]) for key in ("x", "y", "z"))
    sin_x, cos_x = math.sin(rx), math.cos(rx)
    sin_y, cos_y = math.sin(ry), math.cos(ry)
    sin_z, cos_z = math.sin(rz), math.cos(rz)
    after_z = (
        vector[0] * cos_z - vector[1] * sin_z,
        vector[0] * sin_z + vector[1] * cos_z,
        vector[2],
    )
    after_y = (
        after_z[0] * cos_y + after_z[2] * sin_y,
        after_z[1],
        -after_z[0] * sin_y + after_z[2] * cos_y,
    )
    return (
        after_y[0],
        after_y[1] * cos_x - after_y[2] * sin_x,
        after_y[1] * sin_x + after_y[2] * cos_x,
    )


def undirected_angle_deg(
    first: tuple[float, float, float],
    second: tuple[float, float, float],
) -> float:
    dot = max(-1.0, min(1.0, sum(left * right for left, right in zip(first, second))))
    return math.degrees(math.acos(abs(dot)))


def connector_spec(model: str) -> dict[str, Any] | None:
    match = re.fullmatch(r"EQUAL-CROSS-(\d+)-(\d+)", model)
    if match:
        first, second = map(int, match.groups())
        if first == second and first in CROSS_DIAMETERS:
            return {
                "ports": {"P1-Y": first, "P2-Z": first},
                "maximumClearanceMm": {"P1-Y": 0.25, "P2-Z": 0.25},
                "required": 2,
                "status": "ready",
                "family": "cross",
            }
        return None

    match = re.fullmatch(r"EQUAL-T-(\d+)-(\d+)", model)
    if match:
        first, second = map(int, match.groups())
        if first == second and first in T_DIAMETERS:
            return {"ports": {"P1-Z": first, "P2-Y": first}, "required": 2, "status": "ready", "family": "t"}
        return None

    match = re.fullmatch(r"EQUAL-SWIVEL-(\d+)-(\d+)", model)
    if match:
        first, second = map(int, match.groups())
        if first == second and first in SWIVEL_DIAMETERS:
            return {"ports": {"P1-Z": first, "P2-Z": first}, "required": 2, "status": "ready", "family": "swivel"}
        return None

    match = re.fullmatch(r"PARA-(\d+)-(\d+)-C(\d+)", model)
    if match:
        first, second, pitch = map(int, match.groups())
        if first == second and pitch in PARALLEL_PITCHES.get(first, set()):
            return {"ports": {"P1": first, "P2": first}, "required": 2, "status": "ready", "family": "parallel"}
        return None

    match = re.fullmatch(r"ROUND-BASE-(\d+)-D(\d+)", model)
    if match:
        diameter, flange = map(int, match.groups())
        if ROUND_BASES.get(diameter) == flange:
            return {"ports": {"SHAFT": diameter}, "required": 1, "status": "ready", "family": "base"}
        return None

    if model in SK_DIAMETERS:
        return {"ports": {"SHAFT": SK_DIAMETERS[model]}, "required": 1, "status": "ready", "family": "base"}

    match = re.fullmatch(r"LIMITER-D(\d+)-B(\d+)-OD(\d+)", model)
    if match:
        diameter, thickness, outer = map(int, match.groups())
        if LIMITERS.get((diameter, thickness)) == outer:
            return {"ports": {"SHAFT": diameter}, "required": 1, "status": "ready", "family": "stop"}
        return None

    if model == "SINGLE-BORE-CLAMP-10":
        return {"ports": {"SHAFT": 10}, "required": 1, "status": "review", "family": "review"}
    if model == "SHF10":
        return {"ports": {"SHAFT": 10}, "required": 1, "status": "review", "family": "review"}
    if model == "CASTER-BRAKE-2IN-M8":
        return {
            "ports": {},
            "threadedPorts": {"THREAD-M8": 8},
            "required": 0,
            "threadedRequired": 1,
            "status": "review",
            "family": "caster",
        }
    return None


def bore_fits(bore_mm: float, shaft_mm: float, maximum_clearance_mm: float = 2, oversize_tolerance_mm: float = 0.25) -> bool:
    clearance = bore_mm - shaft_mm
    return clearance <= max(maximum_clearance_mm, oversize_tolerance_mm) if clearance >= 0 else -clearance <= oversize_tolerance_mm


def validate(data: Any) -> Report:
    report = Report()
    if not isinstance(data, dict):
        report.error("Root must be a JSON object.")
        return report
    if data.get("schemaVersion") != 1:
        report.error("schemaVersion must equal 1.")

    design = data.get("design")
    if not isinstance(design, dict):
        report.error("design must be an object.")
        design = {}
    if not isinstance(design.get("name"), str) or not design.get("name", "").strip():
        report.error("design.name must be a non-empty string.")
    dimensions = design.get("overallDimensionsMm")
    if not isinstance(dimensions, dict):
        report.error("design.overallDimensionsMm must be an object.")
    else:
        for key in ("width", "depth", "height"):
            if not finite_positive(dimensions.get(key)):
                report.error(f"design.overallDimensionsMm.{key} must be a positive finite number.")
    primary_diameter = design.get("primaryShaftDiameterMm")
    if primary_diameter not in SHAFT_DIAMETERS:
        report.error(f"design.primaryShaftDiameterMm must be one of {sorted(SHAFT_DIAMETERS)}.")

    collections: dict[str, list[Any]] = {}
    for key in ("shafts", "connectors", "panels", "connections", "threadedConnections", "groundedPartIds"):
        value = data.get(key, [] if key == "threadedConnections" else None)
        if not isinstance(value, list):
            report.error(f"{key} must be an array.")
            value = []
        collections[key] = value

    shafts: dict[str, dict[str, Any]] = {}
    connectors: dict[str, dict[str, Any]] = {}
    panels: dict[str, dict[str, Any]] = {}
    all_ids: set[str] = set()

    def register(part: Any, kind: str, target: dict[str, dict[str, Any]]) -> None:
        if not isinstance(part, dict):
            report.error(f"Each {kind} must be an object.")
            return
        part_id = part.get("id")
        if not isinstance(part_id, str) or not part_id.strip():
            report.error(f"Each {kind} needs a non-empty id.")
            return
        if part_id in all_ids:
            report.error(f"Duplicate part id: {part_id}.")
            return
        all_ids.add(part_id)
        target[part_id] = part

    for item in collections["shafts"]:
        register(item, "shaft", shafts)
    for item in collections["connectors"]:
        register(item, "connector", connectors)
    for item in collections["panels"]:
        register(item, "panel", panels)

    if not shafts:
        report.error("At least one shaft is required.")

    shaft_directions: dict[str, tuple[float, float, float]] = {}
    for shaft_id, shaft in shafts.items():
        diameter = shaft.get("diameterMm")
        if diameter not in SHAFT_DIAMETERS:
            report.error(f"{shaft_id}: diameterMm must be one of {sorted(SHAFT_DIAMETERS)}.")
        elif primary_diameter in SHAFT_DIAMETERS and diameter != primary_diameter:
            report.warning(f"{shaft_id}: diameter Ø{diameter} differs from primary Ø{primary_diameter}; validate the mixed interface.")
        length = shaft.get("cutLengthMm")
        if not finite_positive(length):
            report.error(f"{shaft_id}: cutLengthMm must be a positive finite number.")
        elif length > 1000:
            report.warning(f"{shaft_id}: {length:g} mm exceeds recorded 1000 mm stock; confirm supply or split and brace.")
        axis = shaft.get("axis")
        explicit_direction = shaft.get("direction")
        resolved_direction = normalized_direction(explicit_direction) if explicit_direction is not None else None
        if axis is not None and axis not in AXIS_DIRECTIONS:
            report.error(f"{shaft_id}: axis must be x, y, or z when provided.")
        if explicit_direction is not None and resolved_direction is None:
            report.error(f"{shaft_id}: direction must be a non-zero array of three finite numbers.")
        if axis in AXIS_DIRECTIONS and resolved_direction is not None:
            mismatch = undirected_angle_deg(AXIS_DIRECTIONS[axis], resolved_direction)
            if mismatch > ANGLE_MATCH_TOLERANCE_DEG:
                report.error(f"{shaft_id}: axis and direction disagree by {mismatch:.3f}°.")
        final_direction = resolved_direction or AXIS_DIRECTIONS.get(axis)
        if final_direction is None:
            report.error(f"{shaft_id}: provide axis for a cardinal shaft or direction for a diagonal shaft.")
        else:
            shaft_directions[shaft_id] = final_direction

    specs: dict[str, dict[str, Any]] = {}
    for connector_id, connector in connectors.items():
        model = connector.get("model")
        if not isinstance(model, str):
            report.error(f"{connector_id}: model must be a string.")
            continue
        spec = connector_spec(model)
        if spec is None:
            report.error(f"{connector_id}: unknown or invalid stock model {model!r}.")
            continue
        specs[connector_id] = spec
        if spec["status"] == "review":
            report.warning(f"{connector_id}: {model} is review-only; verify supplier dimensions and rating.")
        instance_scale = connector.get("scale", {"x": 1, "y": 1, "z": 1})
        if not isinstance(instance_scale, dict) or not all(
            finite_number(instance_scale.get(key)) and instance_scale[key] != 0 for key in ("x", "y", "z")
        ):
            report.error(f"{connector_id}: scale must contain finite non-zero x, y, and z values; negative values represent mirrors.")
            spec["scale"] = {"x": 1.0, "y": 1.0, "z": 1.0}
        else:
            spec["scale"] = {key: float(instance_scale[key]) for key in ("x", "y", "z")}
        if spec["family"] == "swivel":
            angles = connector.get("swivelAnglesDeg")
            rotation = connector.get("rotationDeg")
            if not isinstance(angles, dict):
                report.error(f"{connector_id}: swivelAnglesDeg with leftDeg and rightDeg is required.")
            else:
                for key in ("leftDeg", "rightDeg"):
                    value = angles.get(key)
                    if not finite_number(value) or not -180 <= value <= 180:
                        report.error(f"{connector_id}: swivelAnglesDeg.{key} must be within -180..180.")
            if not isinstance(rotation, dict):
                report.error(f"{connector_id}: rotationDeg with finite x, y, and z is required.")
            else:
                for key in ("x", "y", "z"):
                    if not finite_number(rotation.get(key)):
                        report.error(f"{connector_id}: rotationDeg.{key} must be a finite number.")
            if (
                isinstance(angles, dict)
                and all(finite_number(angles.get(key)) and -180 <= angles[key] <= 180 for key in ("leftDeg", "rightDeg"))
                and isinstance(rotation, dict)
                and all(finite_number(rotation.get(key)) for key in ("x", "y", "z"))
            ):
                spec["swivelAnglesDeg"] = {key: float(angles[key]) for key in ("leftDeg", "rightDeg")}
                spec["rotationDeg"] = {key: float(rotation[key]) for key in ("x", "y", "z")}
            report.warning(
                f"{connector_id}: swivel center-pivot geometry and locking/load capacity are not certified; "
                "confirm supplier hardware and the locked-use angle."
            )

    graph: dict[str, set[str]] = {part_id: set() for part_id in all_ids}
    connection_count: defaultdict[str, int] = defaultdict(int)
    used_ports: set[tuple[str, str]] = set()
    used_connector_shafts: set[tuple[str, str]] = set()

    for index, connection in enumerate(collections["connections"]):
        label = f"connections[{index}]"
        if not isinstance(connection, dict):
            report.error(f"{label} must be an object.")
            continue
        connector_id = connection.get("connectorId")
        shaft_id = connection.get("shaftId")
        port_id = connection.get("portId")
        if connector_id not in connectors:
            report.error(f"{label}: unknown connectorId {connector_id!r}.")
            continue
        if shaft_id not in shafts:
            report.error(f"{label}: unknown shaftId {shaft_id!r}.")
            continue
        spec = specs.get(connector_id)
        if spec is None:
            continue
        if port_id not in spec["ports"]:
            report.error(f"{label}: port {port_id!r} is invalid for {connectors[connector_id].get('model')}.")
            continue
        port_key = (connector_id, port_id)
        if port_key in used_ports:
            report.error(f"{label}: connector port {connector_id}/{port_id} is already occupied.")
            continue
        pair_key = (connector_id, shaft_id)
        if pair_key in used_connector_shafts:
            report.error(f"{label}: one connector cannot consume the same shaft through multiple ports.")
            continue
        used_ports.add(port_key)
        used_connector_shafts.add(pair_key)
        bore = spec["ports"][port_id]
        shaft_diameter = shafts[shaft_id].get("diameterMm")
        maximum_clearance = spec.get("maximumClearanceMm", {}).get(port_id, 2)
        if isinstance(shaft_diameter, (int, float)) and not bore_fits(bore, shaft_diameter, maximum_clearance):
            report.error(
                f"{label}: Ø{shaft_diameter:g} shaft does not fit Ø{bore:g} bore "
                f"(this port allows at most {maximum_clearance:g} mm bore clearance; shaft at most 0.25 mm larger)."
            )
        angle = connection.get("axisAngleDeg")
        if not finite_number(angle):
            report.error(f"{label}: axisAngleDeg must be a finite measured number.")
        elif angle < 0 or angle > 5:
            report.error(f"{label}: axisAngleDeg must be within 0..5°; got {angle:g}°.")
        if (
            spec.get("family") == "swivel"
            and "swivelAnglesDeg" in spec
            and shaft_id in shaft_directions
        ):
            side_key = "leftDeg" if port_id == "P1-Z" else "rightDeg"
            internal_angle = math.radians(spec["swivelAnglesDeg"][side_key])
            local_direction = (0.0, -math.sin(internal_angle), math.cos(internal_angle))
            local_direction = normalized_direction([
                local_direction[0] * spec["scale"]["x"],
                local_direction[1] * spec["scale"]["y"],
                local_direction[2] * spec["scale"]["z"],
            ])
            assert local_direction is not None
            world_direction = rotate_xyz(local_direction, spec["rotationDeg"])
            computed_angle = undirected_angle_deg(world_direction, shaft_directions[shaft_id])
            if computed_angle > 5:
                report.error(
                    f"{label}: derived {port_id} direction misses {shaft_id} by "
                    f"{computed_angle:.3f}° after swivel and instance rotations."
                )
            if finite_number(angle) and abs(float(angle) - computed_angle) > ANGLE_MATCH_TOLERANCE_DEG:
                report.error(
                    f"{label}: axisAngleDeg {float(angle):g}° disagrees with the derived "
                    f"{computed_angle:.3f}° by more than {ANGLE_MATCH_TOLERANCE_DEG:g}°."
                )
        connection_count[connector_id] += 1
        graph[connector_id].add(shaft_id)
        graph[shaft_id].add(connector_id)

    threaded_connection_count: defaultdict[str, int] = defaultdict(int)
    for index, connection in enumerate(collections["threadedConnections"]):
        label = f"threadedConnections[{index}]"
        if not isinstance(connection, dict):
            report.error(f"{label} must be an object.")
            continue
        stem_id = connection.get("stemConnectorId")
        bore_id = connection.get("boreConnectorId")
        stem_port_id = connection.get("stemPortId")
        bore_port_id = connection.get("borePortId")
        if stem_id not in connectors or bore_id not in connectors:
            report.error(f"{label}: stemConnectorId and boreConnectorId must reference connector parts.")
            continue
        stem_spec = specs.get(stem_id)
        bore_spec = specs.get(bore_id)
        if stem_spec is None or bore_spec is None:
            continue
        stem_diameter = stem_spec.get("threadedPorts", {}).get(stem_port_id)
        bore_diameter = bore_spec.get("ports", {}).get(bore_port_id)
        if stem_diameter is None:
            report.error(f"{label}: {stem_id}/{stem_port_id} is not a valid threaded stem port.")
            continue
        if bore_diameter is None:
            report.error(f"{label}: {bore_id}/{bore_port_id} is not a valid shaft-bore port.")
            continue
        if set((connection.get("fixedPartId"), connection.get("movingPartId"))) != {stem_id, bore_id}:
            report.error(f"{label}: fixedPartId and movingPartId must name the stem/bore pair and preserve selection order.")
        for port_key in ((stem_id, stem_port_id), (bore_id, bore_port_id)):
            if port_key in used_ports:
                report.error(f"{label}: connector port {port_key[0]}/{port_key[1]} is already occupied.")
            else:
                used_ports.add(port_key)
        if not bore_fits(bore_diameter, stem_diameter, 0.25, 0.25):
            report.error(f"{label}: M{stem_diameter:g} stem does not strictly fit Ø{bore_diameter:g} bore within 0.25 mm.")
        angle = connection.get("axisAngleDeg")
        if not finite_number(angle):
            report.error(f"{label}: axisAngleDeg must be a finite measured number.")
        elif angle < 0 or angle > 7.5:
            report.error(f"{label}: threaded axisAngleDeg must be within 0..7.5°; got {angle:g}°.")
        threaded_connection_count[stem_id] += 1
        connection_count[bore_id] += 1
        graph[stem_id].add(bore_id)
        graph[bore_id].add(stem_id)

    for connector_id, spec in specs.items():
        actual = connection_count[connector_id]
        if actual < spec["required"]:
            report.error(
                f"{connector_id}: has {actual}/{spec['required']} required shaft relations "
                f"for {connectors[connector_id].get('model')}."
            )
        threaded_actual = threaded_connection_count[connector_id]
        if threaded_actual < spec.get("threadedRequired", 0):
            report.error(
                f"{connector_id}: has {threaded_actual}/{spec['threadedRequired']} required threaded relations "
                f"for {connectors[connector_id].get('model')}."
            )

    valid_panel_models = {"PANEL-001", "PEGBOARD-600-450-P25"}
    for panel_id, panel in panels.items():
        model = panel.get("model")
        if model not in valid_panel_models:
            report.error(f"{panel_id}: unknown panel model {model!r}.")
        panel_dimensions = panel.get("dimensionsMm")
        if not isinstance(panel_dimensions, dict):
            report.error(f"{panel_id}: dimensionsMm must be an object.")
        else:
            for key in ("width", "depth", "thickness"):
                if not finite_positive(panel_dimensions.get(key)):
                    report.error(f"{panel_id}: dimensionsMm.{key} must be positive.")
        supports = panel.get("supportIds")
        if not isinstance(supports, list):
            report.error(f"{panel_id}: supportIds must be an array.")
            continue
        unique_supports = set()
        for support_id in supports:
            if support_id not in shafts and support_id not in connectors:
                report.error(f"{panel_id}: unknown supportId {support_id!r}.")
                continue
            unique_supports.add(support_id)
            graph[panel_id].add(support_id)
            graph[support_id].add(panel_id)
        if len(unique_supports) < 2:
            report.error(f"{panel_id}: needs at least 2 independent support sources; found {len(unique_supports)}.")
        elif len(unique_supports) < 4:
            report.warning(f"{panel_id}: has {len(unique_supports)} supports; verify span/load or prefer four-point support.")

    grounded = collections["groundedPartIds"]
    grounded_set: set[str] = set()
    for part_id in grounded:
        if part_id not in all_ids:
            report.error(f"groundedPartIds contains unknown part {part_id!r}.")
        else:
            grounded_set.add(part_id)
    if not grounded_set and all_ids:
        report.error("At least one grounded or explicitly fixed part is required.")
    elif grounded_set:
        reached = set(grounded_set)
        queue = deque(grounded_set)
        while queue:
            current = queue.popleft()
            for neighbor in graph[current]:
                if neighbor not in reached:
                    reached.add(neighbor)
                    queue.append(neighbor)
        unsupported = sorted(all_ids - reached)
        if unsupported:
            report.error(f"No grounded/fixed load path for: {', '.join(unsupported)}.")

    stability = data.get("stability")
    if not isinstance(stability, dict):
        report.warning("stability block is missing; anti-tip geometry was not checked.")
    else:
        footprint = stability.get("supportFootprintMm")
        projection = stability.get("loadedCenterOfMassProjectionMm")
        desired = stability.get("minimumDesiredMarginMm", 20)
        if not isinstance(footprint, dict) or not finite_positive(footprint.get("width")) or not finite_positive(footprint.get("depth")):
            report.error("stability.supportFootprintMm needs positive width and depth.")
        elif not isinstance(projection, dict) or not all(
            isinstance(projection.get(key), (int, float))
            and not isinstance(projection.get(key), bool)
            and math.isfinite(projection.get(key))
            for key in ("xFromCenter", "zFromCenter")
        ):
            report.error("stability.loadedCenterOfMassProjectionMm needs finite xFromCenter and zFromCenter.")
        elif not isinstance(desired, (int, float)) or isinstance(desired, bool) or not math.isfinite(desired) or desired < 0:
            report.error("stability.minimumDesiredMarginMm must be a non-negative finite number.")
        else:
            margin = min(
                footprint["width"] / 2 - abs(projection["xFromCenter"]),
                footprint["depth"] / 2 - abs(projection["zFromCenter"]),
            )
            if margin < 0:
                report.error(f"Loaded center-of-mass projection is outside the footprint by {-margin:g} mm.")
            elif margin < desired:
                report.warning(f"Anti-tip margin is {margin:g} mm, below the desired {desired:g} mm.")

    assumptions = data.get("assumptions")
    open_checks = data.get("openChecks")
    if not isinstance(assumptions, list):
        report.warning("assumptions should be an array of explicit design assumptions.")
    if not isinstance(open_checks, list) or not open_checks:
        report.warning("openChecks should list at least supplier/load/measurement checks before building.")
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("design_json", type=Path)
    parser.add_argument("--json", action="store_true", dest="json_output", help="Print the report as JSON.")
    args = parser.parse_args()

    try:
        data = json.loads(args.design_json.read_text(encoding="utf-8"))
    except FileNotFoundError:
        print(f"ERROR: file not found: {args.design_json}", file=sys.stderr)
        return 2
    except (OSError, json.JSONDecodeError) as exc:
        print(f"ERROR: cannot read valid JSON: {exc}", file=sys.stderr)
        return 2

    report = validate(data)
    if args.json_output:
        print(json.dumps(
            {"valid": not report.errors, "errors": report.errors, "warnings": report.warnings},
            ensure_ascii=False,
            indent=2,
        ))
    else:
        for error in report.errors:
            print(f"ERROR: {error}")
        for warning in report.warnings:
            print(f"WARNING: {warning}")
        print(f"{'VALID' if not report.errors else 'INVALID'}: {len(report.errors)} error(s), {len(report.warnings)} warning(s)")
    return 0 if not report.errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
