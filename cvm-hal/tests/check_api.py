#!/usr/bin/env python3
"""Check downstream EXTI usage and ownership errors; requires a generated PAC."""

import json
import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
PRELUDE = """#![no_std]
use cvm_hal::{exti::ExtiInput, gpio::{Input, Pull}, Peripherals};
cvm_hal::bind_interrupts!(struct Irqs {
    PORT => cvm_hal::exti::InterruptHandler;
});
"""

CASES = [
    (
        "independent pins, reborrow, from_input, and standard traits",
        """
fn accepts_traits<T: embedded_hal::digital::InputPin + embedded_hal_async::digital::Wait>(_: &mut T) {}
pub async fn example(mut p: Peripherals) {
    {
        let mut a = ExtiInput::new(p.PA00.reborrow(), Pull::Up, Irqs);
        let input = Input::new(p.PB00, Pull::Down);
        let mut b = ExtiInput::from_input(input, Irqs);
        accepts_traits(&mut a);
        accepts_traits(&mut b);
        let fa = a.wait_for_rising_edge();
        let fb = b.wait_for_any_edge();
        drop((fa, fb));
        embedded_hal_async::digital::Wait::wait_for_low(&mut a).await.unwrap();
    }
    let _again = Input::new(p.PA00, Pull::None);
}
""",
        None,
    ),
    (
        "one Peri cannot be consumed twice",
        """
pub fn example(p: Peripherals) {
    let _a = ExtiInput::new(p.PA00, Pull::Up, Irqs);
    let _b = ExtiInput::new(p.PA00, Pull::Up, Irqs);
}
""",
        "E0382",
    ),
    (
        "two waits cannot borrow one input simultaneously",
        """
pub fn example(p: Peripherals) {
    let mut a = ExtiInput::new(p.PA00, Pull::Up, Irqs);
    let first = a.wait_for_high();
    let second = a.wait_for_low();
    drop((first, second));
}
""",
        "E0499",
    ),
    (
        "a copied marker is not an ownership token",
        """
pub fn example(p: Peripherals) {
    let marker = *p.PA00;
    let _a = ExtiInput::new(marker, Pull::Up, Irqs);
}
""",
        "E0308",
    ),
    (
        "an interrupt binding is required",
        """
pub fn example(p: Peripherals) {
    let _a = ExtiInput::new(p.PA00, Pull::Up, ());
}
""",
        "E0277",
    ),
    (
        "reborrow keeps the original Peri unavailable while in use",
        """
pub fn example(mut p: Peripherals) {
    let mut a = ExtiInput::new(p.PA00.reborrow(), Pull::Up, Irqs);
    let _b = Input::new(p.PA00.reborrow(), Pull::None);
    let _future = a.wait_for_high();
}
""",
        "E0499",
    ),
]


def main():
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(target / "hal-api-tests"))
    with tempfile.TemporaryDirectory(prefix="hal-api-", dir=target) as temporary:
        project = Path(temporary)
        (project / "src").mkdir()
        (project / "Cargo.toml").write_text(
            '[package]\nname = "cvm-hal-api-check"\nversion = "0.0.0"\nedition = "2021"\n'
            '[workspace]\n[dependencies]\n'
            f'cvm-hal = {{ path = {json.dumps(str(ROOT / "cvm-hal"))}, features = ["cvm012x", "rt"] }}\n'
            'embedded-hal = "1.0"\nembedded-hal-async = "1.0"\n'
        )
        # The documentation example is a library usage snippet, not board firmware.
        doc = (ROOT / "docs/cvm012x-exti.md").read_text()
        snippet = doc.split("```rust\n", 1)[1].split("```", 1)[0]
        cases = [("documented usage", snippet, None)] + [
            (name, PRELUDE + body, error) for name, body, error in CASES
        ]
        for name, source, expected in cases:
            (project / "src/lib.rs").write_text(source)
            result = subprocess.run(
                ["cargo", "check", "--offline", "--manifest-path", str(project / "Cargo.toml"),
                 "--target", "thumbv6m-none-eabi", "--message-format=json"],
                cwd=ROOT, env=env, capture_output=True, text=True,
            )
            errors = []
            for line in result.stdout.splitlines():
                message = json.loads(line)
                if message.get("reason") == "compiler-message":
                    diagnostic = message["message"]
                    if diagnostic.get("level") == "error":
                        errors.append((diagnostic.get("code") or {}).get("code"))
            if expected is None:
                passed = result.returncode == 0
            else:
                passed = result.returncode != 0 and expected in errors
            if not passed:
                raise SystemExit(f"FAIL: {name}\n{result.stderr}\n{result.stdout}")
            print(f"PASS: {name}", flush=True)


if __name__ == "__main__":
    main()
