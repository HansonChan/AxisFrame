#!/usr/bin/env python3
"""Regression tests for the AxisFrame DIY validation plan."""

from __future__ import annotations

import unittest

from validate_design import validate


def base_plan() -> dict:
    return {
        "schemaVersion": 1,
        "design": {
            "name": "Swivel regression",
            "overallDimensionsMm": {"width": 400, "depth": 300, "height": 500},
            "primaryShaftDiameterMm": 10,
        },
        "shafts": [
            {"id": "R-Z", "diameterMm": 10, "cutLengthMm": 500, "axis": "z"},
            {
                "id": "R-D",
                "diameterMm": 10,
                "cutLengthMm": 400,
                "direction": [0, -0.70710678, 0.70710678],
            },
        ],
        "connectors": [
            {
                "id": "J-S",
                "model": "EQUAL-SWIVEL-10-10",
                "swivelAnglesDeg": {"leftDeg": 0, "rightDeg": 45},
                "rotationDeg": {"x": 0, "y": 0, "z": 0},
            }
        ],
        "panels": [],
        "connections": [
            {"connectorId": "J-S", "portId": "P1-Z", "shaftId": "R-Z", "axisAngleDeg": 0},
            {"connectorId": "J-S", "portId": "P2-Z", "shaftId": "R-D", "axisAngleDeg": 0},
        ],
        "threadedConnections": [],
        "groundedPartIds": ["R-Z"],
        "stability": {
            "supportFootprintMm": {"width": 400, "depth": 300},
            "loadedCenterOfMassProjectionMm": {"xFromCenter": 0, "zFromCenter": 0},
            "minimumDesiredMarginMm": 20,
        },
        "assumptions": ["The swivel is locked before loading."],
        "openChecks": ["Confirm center-pivot lock and rated load with the supplier."],
    }


class ValidateDesignTests(unittest.TestCase):
    def test_valid_swivel_with_diagonal_shaft(self) -> None:
        report = validate(base_plan())
        self.assertEqual(report.errors, [])
        self.assertTrue(any("center-pivot" in warning for warning in report.warnings))

    def test_swivel_requires_internal_angles_and_instance_rotation(self) -> None:
        plan = base_plan()
        plan["connectors"][0].pop("swivelAnglesDeg")
        plan["connectors"][0].pop("rotationDeg")
        report = validate(plan)
        self.assertTrue(any("swivelAnglesDeg" in error for error in report.errors))
        self.assertTrue(any("rotationDeg" in error for error in report.errors))

    def test_swivel_rejects_out_of_range_angle(self) -> None:
        plan = base_plan()
        plan["connectors"][0]["swivelAnglesDeg"]["rightDeg"] = 181
        report = validate(plan)
        self.assertTrue(any("rightDeg must be within" in error for error in report.errors))

    def test_swivel_derives_port_direction_instead_of_trusting_zero(self) -> None:
        plan = base_plan()
        plan["shafts"][1] = {"id": "R-D", "diameterMm": 10, "cutLengthMm": 400, "axis": "x"}
        report = validate(plan)
        self.assertTrue(any("derived P2-Z direction misses R-D" in error for error in report.errors))
        self.assertTrue(any("disagrees with the derived" in error for error in report.errors))

    def test_existing_fixed_connector_plan_remains_valid(self) -> None:
        plan = base_plan()
        plan["shafts"] = [
            {"id": "R-Y", "diameterMm": 10, "cutLengthMm": 500, "axis": "y"},
            {"id": "R-Z", "diameterMm": 10, "cutLengthMm": 400, "axis": "z"},
        ]
        plan["connectors"] = [{"id": "J-C", "model": "EQUAL-CROSS-10-10"}]
        plan["connections"] = [
            {"connectorId": "J-C", "portId": "P1-Y", "shaftId": "R-Y", "axisAngleDeg": 0},
            {"connectorId": "J-C", "portId": "P2-Z", "shaftId": "R-Z", "axisAngleDeg": 0},
        ]
        plan["groundedPartIds"] = ["R-Y"]
        report = validate(plan)
        self.assertEqual(report.errors, [])

    def test_equal_cross_requires_matching_stock_shaft_diameter(self) -> None:
        plan = base_plan()
        plan["design"]["primaryShaftDiameterMm"] = 8
        plan["shafts"] = [
            {"id": "R-Y", "diameterMm": 8, "cutLengthMm": 500, "axis": "y"},
            {"id": "R-Z", "diameterMm": 8, "cutLengthMm": 400, "axis": "z"},
        ]
        plan["connectors"] = [{"id": "J-C", "model": "EQUAL-CROSS-10-10"}]
        plan["connections"] = [
            {"connectorId": "J-C", "portId": "P1-Y", "shaftId": "R-Y", "axisAngleDeg": 0},
            {"connectorId": "J-C", "portId": "P2-Z", "shaftId": "R-Z", "axisAngleDeg": 0},
        ]
        plan["groundedPartIds"] = ["R-Y"]
        report = validate(plan)
        self.assertTrue(any("allows at most 0.25 mm" in error for error in report.errors))

    def test_mirrored_swivel_scale_changes_derived_port_direction(self) -> None:
        plan = base_plan()
        plan["connectors"][0]["scale"] = {"x": 1, "y": 1, "z": -1}
        report = validate(plan)
        self.assertTrue(any("derived P2-Z direction misses R-D" in error for error in report.errors))

    def test_m8_caster_requires_a_strict_threaded_bore_relation(self) -> None:
        plan = base_plan()
        plan["shafts"] = [
            {"id": "R-Y", "diameterMm": 8, "cutLengthMm": 500, "axis": "y"},
            {"id": "R-Z", "diameterMm": 8, "cutLengthMm": 400, "axis": "z"},
        ]
        plan["design"]["primaryShaftDiameterMm"] = 8
        plan["connectors"] = [
            {"id": "J-C", "model": "EQUAL-CROSS-8-8"},
            {"id": "J-B", "model": "ROUND-BASE-8-D39"},
            {"id": "J-W", "model": "CASTER-BRAKE-2IN-M8"},
        ]
        plan["connections"] = [
            {"connectorId": "J-C", "portId": "P1-Y", "shaftId": "R-Y", "axisAngleDeg": 0},
            {"connectorId": "J-C", "portId": "P2-Z", "shaftId": "R-Z", "axisAngleDeg": 0},
        ]
        plan["threadedConnections"] = [{
            "fixedPartId": "J-B",
            "movingPartId": "J-W",
            "stemConnectorId": "J-W",
            "stemPortId": "THREAD-M8",
            "boreConnectorId": "J-B",
            "borePortId": "SHAFT",
            "axisAngleDeg": 0,
        }]
        plan["groundedPartIds"] = ["R-Y", "J-W"]
        report = validate(plan)
        self.assertEqual(report.errors, [])
        self.assertTrue(any("review-only" in warning for warning in report.warnings))

        plan["threadedConnections"][0]["boreConnectorId"] = "J-C"
        plan["threadedConnections"][0]["borePortId"] = "P2-Z"
        plan["threadedConnections"][0]["fixedPartId"] = "J-C"
        plan["threadedConnections"][0]["axisAngleDeg"] = 8
        report = validate(plan)
        self.assertTrue(any("already occupied" in error for error in report.errors))
        self.assertTrue(any("within 0..7.5" in error for error in report.errors))


if __name__ == "__main__":
    unittest.main()
