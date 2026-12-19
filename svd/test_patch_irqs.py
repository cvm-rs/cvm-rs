"""Source-only regression tests; no vendor SDK required."""

from pathlib import Path
import tempfile
import unittest
import xml.etree.ElementTree as ET

from patch_irqs import patch


class IrqPatchTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.source = Path(self.temp.name) / "input.svd"
        self.output = Path(self.temp.name) / "output.svd"
        self.source.write_text(
            '<device><name>M012x</name><peripherals><peripheral>'
            '<name>UART0_INST</name><baseAddress>0x4006A000</baseAddress>'
            '<registers><register><name>DATA</name><addressOffset>0</addressOffset>'
            '</register></registers></peripheral></peripherals></device>'
        )

    def test_complete_idempotent_and_preserves_registers(self):
        original = self.source.read_bytes()
        patch(self.source, self.output)
        root = ET.parse(self.output).getroot()
        irqs = root.findall(".//interrupt")
        self.assertEqual([int(i.findtext("value")) for i in irqs], list(range(32)))
        self.assertEqual(irqs[-1].findtext("name"), "TOUCH")
        self.assertEqual(
            ET.tostring(root.find("./peripherals/peripheral")),
            ET.tostring(ET.fromstring(original).find("./peripherals/peripheral")),
        )
        self.assertEqual(self.source.read_bytes(), original)
        second = self.output.with_name("second.svd")
        patch(self.output, second)
        self.assertEqual(self.output.read_bytes(), second.read_bytes())

    def test_rejects_conflicting_irq(self):
        root = ET.parse(self.source)
        irq = ET.SubElement(root.find("./peripherals/peripheral"), "interrupt")
        ET.SubElement(irq, "name").text = "TOUCH"
        ET.SubElement(irq, "value").text = "30"
        root.write(self.source)
        with self.assertRaisesRegex(ValueError, "Conflicting IRQ"):
            patch(self.source, self.output)
        self.assertFalse(self.output.exists())

    def test_rejects_other_device_and_overwrite(self):
        with self.assertRaisesRegex(ValueError, "overwrite"):
            patch(self.source, self.source)
        self.source.write_text(self.source.read_text().replace("M012x", "M011x"))
        with self.assertRaisesRegex(ValueError, "Expected the CVM012x"):
            patch(self.source, self.output)


if __name__ == "__main__":
    unittest.main()
