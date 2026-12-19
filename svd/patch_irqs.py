"""Add the reviewed CVM012x IRQ table without changing vendor registers.

The registerless peripheral is an SVD metadata container, not an MMIO device.
svd2rust consumes its interrupts but emits no peripheral/register API for it.
"""

import argparse
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def patch(source, destination):
    if source.resolve() == destination.resolve():
        raise ValueError("Output must not overwrite the input SVD")
    data = json.loads(
        Path(__file__).with_name("patches").joinpath("cvm012x-irqs.json").read_text()
    )
    tree = ET.parse(source)
    root = tree.getroot()
    if root.findtext("name") != data["device"]:
        raise ValueError("Expected the CVM012x (M012x) SVD")
    expected = {entry["name"]: entry["value"] for entry in data["interrupts"]}
    if len(expected) != 32 or sorted(expected.values()) != list(range(32)):
        raise ValueError("Expected 32 unique IRQ names and numbers 0..31")
    existing = {}
    for irq in root.findall("./peripherals/peripheral/interrupt"):
        name, value = irq.findtext("name"), int(irq.findtext("value"), 0)
        if name not in expected or value != expected[name]:
            raise ValueError(f"Conflicting IRQ: {name} = {value}")
        existing[name] = value
    missing = [entry for entry in data["interrupts"] if entry["name"] not in existing]
    if missing:
        peripherals = root.find("peripherals")
        if peripherals is None:
            raise ValueError("SVD has no peripherals")
        name = "CVM012X_INTERRUPTS"
        if any(p.findtext("name") == name for p in peripherals):
            raise ValueError("Incomplete IRQ metadata container already exists")
        container = ET.SubElement(peripherals, "peripheral")
        ET.SubElement(container, "name").text = name
        ET.SubElement(container, "description").text = (
            "IRQ metadata only; no registers or physical base address"
        )
        # Required by the SVD schema; not used for MMIO (there are no registers).
        ET.SubElement(container, "baseAddress").text = "0x0"
        for entry in missing:
            irq = ET.SubElement(container, "interrupt")
            ET.SubElement(irq, "name").text = entry["name"]
            ET.SubElement(irq, "value").text = str(entry["value"])
    destination.parent.mkdir(parents=True, exist_ok=True)
    tree.write(destination, encoding="utf-8", xml_declaration=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    patch(args.source, args.destination)
