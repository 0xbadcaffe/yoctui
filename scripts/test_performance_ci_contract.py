from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


class PerformanceCiContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        cls.fast = (ROOT / "scripts/verify-performance-ci-fast.sh").read_text(encoding="utf-8")

    def test_fast_job_covers_required_deterministic_paths(self) -> None:
        self.assertIn("performance-fast:", self.workflow)
        self.assertIn("./scripts/verify-performance-ci-fast.sh", self.workflow)
        for required in (
            "test-idle-event-loops.py",
            "render_scheduler",
            "task_batches_coalesce_progress_and_preserve_terminal_failures",
            "high_volume_logs_remain_within_retention_limits",
            "--harness",
            "--backpressure",
        ):
            self.assertIn(required, self.fast)

    def test_long_and_live_work_are_not_pull_request_gates(self) -> None:
        self.assertIn("performance-scheduled:", self.workflow)
        self.assertIn("performance-live-poky:", self.workflow)
        scheduled = self.workflow.split("performance-scheduled:", 1)[1]
        live = self.workflow.split("performance-live-poky:", 1)[1]
        condition = "github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'"
        self.assertIn(condition, scheduled)
        self.assertIn(condition, live)
        self.assertIn("./scripts/verify-low-overhead.sh", scheduled)
        self.assertIn("./scripts/verify-low-overhead.sh artifacts/performance/ci", scheduled)
        self.assertIn("tee artifacts/performance/ci/low-overhead.log", scheduled)
        self.assertIn("--sample-seconds 1800", scheduled)
        self.assertNotIn("Validate retained profiles", scheduled)
        self.assertIn("--output artifacts/performance/ci/real-poky.json", live)
        self.assertIn("capture-real-poky-performance.py", live)
        self.assertIn("YOCTUI_LIVE_PERFORMANCE", live)

    def test_every_performance_job_uploads_failure_evidence(self) -> None:
        performance = self.workflow.split("performance-fast:", 1)[1]
        self.assertGreaterEqual(performance.count("actions/upload-artifact@v4"), 3)
        self.assertGreaterEqual(performance.count("if: always()"), 3)
        self.assertIn("artifacts/performance/ci/", performance)

    def test_steady_state_gate_keeps_samples_when_measurement_fails(self) -> None:
        with tempfile.TemporaryDirectory(prefix="yoctui-cpu-gate-") as directory:
            root = Path(directory)
            subprocess.run(["git", "init", "-q", root], check=True)
            subprocess.run(
                ["git", "-c", "user.name=Roy Cohen", "-c", "user.email=roy@0xbadcaffe.dev",
                 "commit", "--allow-empty", "-qm", "Fixture"],
                cwd=root, check=True, capture_output=True,
            )
            scripts = root / "scripts"
            scripts.mkdir()
            gate = scripts / "verify-low-overhead.sh"
            shutil.copy2(ROOT / "scripts" / gate.name, gate)
            (scripts / "test_measure_low_overhead.py").write_text(
                "from unittest import TestCase\n"
                "class Fixture(TestCase):\n"
                "    def test_can_measure(self):\n"
                "        pass\n",
                encoding="utf-8",
            )
            measure = scripts / "measure-low-overhead.py"
            measure.write_text(
                '#!/usr/bin/env python3\n'
                'from pathlib import Path\n'
                'import sys\n'
                'output = Path(sys.argv[sys.argv.index("--output-directory") + 1])\n'
                '(output / "idle-daemon.json").write_text("{}\\n")\n'
                'raise SystemExit("simulated CPU limit failure")\n',
                encoding="utf-8",
            )
            measure.chmod(0o700)
            binary = root / "target/release/yoctui"
            binary.parent.mkdir(parents=True)
            binary.touch(mode=0o700)
            output = root / "artifacts/performance/ci"
            result = subprocess.run([gate, output], cwd=root, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("simulated CPU limit failure", result.stderr)
            samples = list(output.glob("low-overhead.*/idle-daemon.json"))
            self.assertEqual(len(samples), 1, result.stdout)
            self.assertEqual(samples[0].read_text(encoding="utf-8"), "{}\n")

    def test_saturation_gate_uses_aggregate_load_not_a_per_worker_floor(self) -> None:
        source = (ROOT / "scripts/verify-saturation-responsiveness.sh").read_text(
            encoding="utf-8"
        )
        harness = source.split("verify_harness() {", 1)[1].split(
            "verify_bitbake_connection() {", 1
        )[0]
        self.assertIn("--minimum-worker-cpu-percent 0", harness)
        self.assertIn('mean_worker_cpu_percent"] < 25', harness)
        self.assertNotIn('minimum_worker_cpu_percent"] < 60', harness)

    def test_performance_gate_keeps_executable_limits(self) -> None:
        contract = (ROOT / "scripts/verify-performance/contract_and_baseline.sh").read_text(
            encoding="utf-8"
        )
        self.assertIn("key press to visible frame p95 <=100 ms", contract)
        self.assertIn("sixty raw samples", contract)
        self.assertIn("baseline artifact digest mismatch", contract)
        self.assertNotIn("verify_all_done", contract)

    def test_completion_fuzzing_is_network_independent(self) -> None:
        fuzz = (ROOT / "scripts/test-fuzz.sh").read_text(encoding="utf-8")
        self.assertIn("export CARGO_NET_OFFLINE=true", fuzz)


if __name__ == "__main__":
    unittest.main()
