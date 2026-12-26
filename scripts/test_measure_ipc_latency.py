import importlib.util
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch


def load_measurement():
    path = Path(__file__).with_name("measure-ipc-latency.py")
    spec = importlib.util.spec_from_file_location("measure_ipc_latency", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


measurement = load_measurement()


class IpcLatencyMeasurementTests(unittest.TestCase):
    def test_fixture_uses_its_own_initialized_build_shell(self):
        with TemporaryDirectory() as directory, patch.dict(
            os.environ, {"YOCTUI_BUILD_DIR": "/other/build", "BUILDDIR": "/other/build"}
        ), patch.object(measurement.subprocess, "Popen", side_effect=OSError("probe")) as start:
            with self.assertRaisesRegex(OSError, "probe"):
                measurement.start_daemon(Path("yoctui"), Path(directory))
            env = start.call_args.kwargs["env"]
            self.assertNotIn("YOCTUI_BUILD_DIR", env)
            self.assertEqual(env["BUILDDIR"], str(Path(directory) / "build"))
            self.assertEqual(os.environ["YOCTUI_BUILD_DIR"], "/other/build")

    def test_cancellation_requires_the_matching_cancelled_job(self):
        observation = Mock()
        observation.job_states = {1: {"lifecycle": "cancelled"}}
        measurement.wait_for_cancellation(observation, 1)
        for state in ("failed", "lost", "exited"):
            with self.subTest(state=state):
                observation.job_states[2] = {"lifecycle": state}
                with self.assertRaisesRegex(RuntimeError, f"job 2, got {state}"):
                    measurement.wait_for_cancellation(observation, 2)
        observation.receive.assert_not_called()

    def test_replacement_snapshot_can_complete_a_pending_cancellation(self):
        client = Mock()
        snapshot = {
            "type": "snapshot",
            "jobs": [{"id": 1, "lifecycle": "cancelled"}],
            "build_events": [{"type": "disconnected"}],
        }
        client.receive.side_effect = [(snapshot, 123)]
        observation = measurement.Observation(client, 1, 0)
        observation.job_states = {1: {"lifecycle": "running"}, 2: {"lifecycle": "running"}}
        measurement.wait_for_cancellation(observation, 1)
        self.assertNotIn(2, observation.job_states)
        self.assertEqual(observation.backend_disconnects, 1)
        self.assertEqual(observation.event_samples, [])

    def test_metadata_wait_unwraps_timestamped_events_and_matches_instance(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "daemon.json").write_text('{"daemon_instance_id": [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]}')
            client = Mock()
            metadata = measurement.MetadataClient(client, root / "daemon.sock")
            snapshot = {
                "daemon_instance_id": list(range(1, 17)),
                "sequence": 1,
                "generation": 1,
                "build_events": [{"type": "workspace", "data": {"build_dir": directory}}],
            }
            client.receive.side_effect = [None, ({
                "type": "event",
                "sequence": 2,
                "generation": 2,
                "event": {"type": "log", "data": {
                    "source": "daemon-metadata",
                    "message": "Initial workspace and recipe inventory ready",
                }},
            }, 456)]
            self.assertEqual(measurement.wait_for_metadata_ready(metadata, snapshot, root), 2)
            with self.assertRaisesRegex(RuntimeError, "daemon instance changed"):
                measurement.wait_for_metadata_ready(
                    metadata, {**snapshot, "daemon_instance_id": [0] * 16}, root
                )

    def test_live_handshake_uses_current_daemon_protocol(self):
        client = object.__new__(measurement.ProtocolClient)
        client.client_id = [71] * 16
        client.send = Mock()
        client.receive = Mock(side_effect=[
            ({"type": "hello"}, 0),
            ({"type": "attached", "snapshot": {"generation": 1}}, 0),
        ])
        self.assertEqual(client.attach(), {"generation": 1})
        hello = client.send.call_args_list[0].args[0]
        source = (Path(__file__).resolve().parents[1] /
                  "crates/yoctui-protocol/src/daemon.rs").read_text()
        for name in ("major", "minor"):
            expected = int(source.split(f"pub const PROTOCOL_{name.upper()}: u16 = ")[1].split(";")[0])
            self.assertEqual(hello["minimum_version"][name], expected)
            self.assertEqual(hello["maximum_version"][name], expected)

    def test_nearest_rank_percentiles_preserve_tail(self):
        values = [float(value) for value in range(1, 101)]
        result = measurement.summarize(values)
        self.assertEqual(result["p50"], 50.0)
        self.assertEqual(result["p95"], 95.0)
        self.assertEqual(result["maximum"], 100.0)

    def test_latency_marker_requires_exact_sequence_and_timestamp(self):
        self.assertEqual(
            measurement.parse_latency_marker("PERF_IPC_LATENCY:17:123456"),
            (17, 123456),
        )
        self.assertIsNone(measurement.parse_latency_marker("ordinary log"))
        self.assertIsNone(measurement.parse_latency_marker("PERF_IPC_LATENCY:x:1"))

    def test_event_sequence_extraction_uses_protocol_envelope(self):
        message = {
            "type": "event",
            "sequence": 81,
            "event": {
                "type": "log",
                "data": {"message": "PERF_IPC_LATENCY:3:900"},
            },
        }
        self.assertEqual(measurement.latency_event(message), (81, 3, 900))

    def test_command_outcome_identity_preserves_rejection_code(self):
        self.assertEqual(
            measurement.outcome_identity(
                {
                    "type": "command_result",
                    "request_id": 7,
                    "outcome": {"type": "rejected", "code": "not_found"},
                }
            ),
            ("rejected", "not_found"),
        )


if __name__ == "__main__":
    unittest.main()
