"""In-memory IMK handoffs only. No macOS, file or SQLite observations."""
from __future__ import annotations

import hashlib
import stat
import sys
import unittest
from dataclasses import replace
from pathlib import Path
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fresh_userdb import Receipt
from restart_identity import Comparison, Node, Observation, Rejected, Role, compare


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def observation(boot: int = 1, device: int = 10) -> Observation:
    nodes = []
    for index, role in enumerate(Role, 1):
        mode = stat.S_IFDIR | 0o755
        if role in (Role.ROOT, Role.RIME):
            mode = stat.S_IFDIR | 0o700
        if role in (Role.DATABASE, Role.WAL, Role.SHM):
            mode = stat.S_IFREG | 0o600
        nodes.append(Node(
            role=role, volume=UUID(int=100), device=device,
            inode=2**40 + index, file_id=2**40 + index,
            birth_ns=100, uid=501, gid=20, mode=mode, flags=0,
            nlink=1 if stat.S_ISREG(mode) else 3, size=4096, mtime_ns=200, ctime_ns=300,
        ))
    return Observation(
        version=2, boot=UUID(int=boot), uid=501, nodes=tuple(nodes),
        unique_internal_apfs=True, persistent_ids_verified=True, file_ids_64bit_verified=True,
        inventory_verified=True, signature_verified=True, registration_verified=True,
        quiescent=True, transaction_clear=True, manifest_sha256=digest(b"manifest"),
        cdhash="a" * 40, candidate_tree_sha256=digest(b"candidate"),
        installed_tree_sha256=digest(b"installed"), database_sha256=digest(b"d" * 4096),
        wal_sha256=digest(b"w" * 4096),
    )


def change(sample: Observation, role: Role, **fields) -> Observation:
    return replace(sample, nodes=tuple(
        replace(node, **fields) if node.role is role else node for node in sample.nodes
    ))


class HandoffTests(unittest.TestCase):
    def setUp(self):
        self.old = observation()
        self.new = observation(boot=2, device=11)

    def reject_invalid(self, sample):
        # Invalid input must fail even if repeated verbatim, or if it compares
        # equal to a valid sample in Python (e.g. True == 1).
        for samples in ((sample, sample, sample), (sample, self.new, self.new),
                        (self.old, sample, self.new), (self.old, self.new, sample)):
            with self.assertRaises(Rejected):
                compare(*samples)

    def test_device_is_only_one_dimension(self):
        for current in (self.old, observation(boot=2)):
            self.assertIs(compare(self.old, current, current), Comparison.SAME_DEVICE)
        self.assertIs(compare(self.old, self.new, self.new), Comparison.RENUMBERED)
        remount = observation(device=11)
        with self.assertRaisesRegex(Rejected, "device_changed_within_boot"):
            compare(self.old, remount, remount)

    def test_legacy_receipt_cannot_supply_a_missing_volume(self):
        def legacy(role):
            node = next(n for n in self.old.nodes if n.role is role)
            return (node.device, node.file_id, node.uid, node.gid,
                    node.mode, node.birth_ns, node.flags)

        raw = Receipt(self.old.manifest_sha256, legacy(Role.SUPPORT),
                      legacy(Role.ROOT), legacy(Role.DATABASE)).encode()
        prior = Receipt.load(raw, digest(raw), self.old.manifest_sha256)
        for current in (self.old, self.new):
            with self.assertRaisesRegex(Rejected, "requires_v2_observation"):
                compare(prior, current, current)
        self.assertEqual(raw, prior.encode())

    def test_unknown_version_boot_or_evidence(self):
        for key, value in (("version", 1), ("version", 3), ("version", 2.0),
                           ("boot", UUID(int=0)), ("boot", None), ("uid", True),
                           ("cdhash", "a" * 39), ("manifest_sha256", "A" * 64),
                           ("candidate_tree_sha256", ""), ("installed_tree_sha256", None),
                           ("database_sha256", "!" * 64), ("wal_sha256", "")):
            with self.subTest(key=key, value=value):
                self.reject_invalid(replace(self.new, **{key: value}))

    def test_unverified_volume_origin_inventory_or_handoff(self):
        for key in ("unique_internal_apfs", "persistent_ids_verified", "file_ids_64bit_verified",
                    "inventory_verified", "signature_verified", "registration_verified",
                    "quiescent", "transaction_clear"):
            for value in (False, None, 1):
                with self.subTest(key=key, value=value):
                    self.reject_invalid(replace(self.new, **{key: value}))

    def test_roles_cannot_be_missing_extra_duplicated_or_aliased(self):
        nodes = self.new.nodes
        for i in range(len(nodes)):
            with self.subTest(role=nodes[i].role):
                self.reject_invalid(replace(self.new, nodes=nodes[:i] + nodes[i + 1:]))
        for invalid in (nodes + nodes[:1], nodes[:-1] + nodes[:1], nodes[::-1], list(nodes)):
            self.reject_invalid(replace(self.new, nodes=invalid))
        self.reject_invalid(change(self.new, Role.SHM, inode=nodes[0].inode, file_id=nodes[0].file_id))

    def test_file_id_must_be_independently_confirmed_without_truncation(self):
        for node in self.new.nodes:
            with self.subTest(role=node.role):
                self.reject_invalid(change(self.new, node.role, inode=node.file_id & 0xffffffff))
                self.reject_invalid(change(self.new, node.role, file_id=node.inode + 1))

    def test_one_node_cannot_move_to_another_device_or_volume(self):
        for role in Role:
            with self.subTest(role=role):
                self.reject_invalid(change(self.new, role, device=10))
                self.reject_invalid(change(self.new, role, volume=UUID(int=200)))

    def test_volume_replacement_even_with_identical_ids_and_bytes(self):
        for sample in (self.old, self.new):
            moved = replace(sample, nodes=tuple(
                replace(n, volume=UUID(int=200)) for n in sample.nodes
            ))
            with self.assertRaisesRegex(Rejected, "object_changed"):
                compare(self.old, moved, moved)
            self.reject_invalid(replace(sample, nodes=tuple(
                replace(n, volume=UUID(int=0)) for n in sample.nodes
            )))

    def test_replacement_reuse_or_attribute_drift_on_any_role(self):
        for role in Role:
            for fields in (dict(inode=2**50, file_id=2**50), dict(birth_ns=101),
                           dict(gid=99), dict(flags=1)):
                with self.subTest(role=role, fields=fields):
                    for sample in (self.old, self.new):
                        other = change(sample, role, **fields)
                        with self.assertRaisesRegex(Rejected, "object_changed"):
                            compare(self.old, other, other)
        other = change(self.new, Role.SUPPORT, mode=stat.S_IFDIR | 0o700)
        with self.assertRaisesRegex(Rejected, "object_changed"):
            compare(self.old, other, other)

    def test_unsafe_attributes_cannot_be_grandfathered(self):
        for role in Role:
            with self.subTest(role=role):
                self.reject_invalid(change(self.new, role, uid=502))
                self.reject_invalid(change(self.new, role, mode=stat.S_IFLNK | 0o700))
                self.reject_invalid(change(self.new, role, mode=stat.S_IFDIR | 0o777))
        for role in (Role.ROOT, Role.RIME):
            self.reject_invalid(change(self.new, role, mode=stat.S_IFDIR | 0o755))
        for role in (Role.DATABASE, Role.WAL, Role.SHM):
            self.reject_invalid(change(self.new, role, nlink=2))
            self.reject_invalid(change(self.new, role, mode=stat.S_IFREG | 0o644))
        for key, value in (("nlink", True), ("size", -1), ("birth_ns", 0),
                           ("device", 0), ("file_id", 2**64), ("flags", False)):
            self.reject_invalid(change(self.new, Role.DATABASE, **{key: value}))

    def test_program_pins_and_both_byte_digests_must_match(self):
        for key in ("manifest_sha256", "cdhash", "candidate_tree_sha256",
                    "installed_tree_sha256", "database_sha256", "wal_sha256"):
            with self.subTest(key=key):
                changed = replace(self.new, **{key: "b" * (40 if key == "cdhash" else 64)})
                reason = "data_changed" if key in ("database_sha256", "wal_sha256") else "program_changed"
                with self.assertRaisesRegex(Rejected, reason):
                    compare(self.old, changed, changed)

    def test_empty_wal_still_needs_a_matching_digest_and_identity(self):
        empty = change(self.old, Role.WAL, size=0)
        self.reject_invalid(empty)
        self.reject_invalid(replace(self.old, wal_sha256=digest(b"")))
        self.reject_invalid(replace(self.old, database_sha256=digest(b"")))
        old = replace(empty, wal_sha256=digest(b""))
        new = replace(change(self.new, Role.WAL, size=0), wal_sha256=digest(b""))
        self.assertIs(compare(old, new, new), Comparison.RENUMBERED)
        other = change(new, Role.WAL, inode=42, file_id=42)
        with self.assertRaisesRegex(Rejected, "object_changed"):
            compare(old, other, other)

    def test_only_shared_ancestor_counters_and_shm_times_can_age(self):
        aged = change(self.new, Role.SHM, mtime_ns=400, ctime_ns=500)
        for role in (Role.HOME, Role.LIBRARY, Role.APPLICATIONS, Role.INPUT_METHODS, Role.SUPPORT):
            aged = change(aged, role, nlink=4, size=8192, mtime_ns=400, ctime_ns=500)
        self.assertIs(compare(self.old, aged, aged), Comparison.RENUMBERED)
        for role in (Role.BUNDLE, Role.ROOT, Role.RIME, Role.DATABASE, Role.WAL, Role.SHM):
            for key in ("size", "mtime_ns", "ctime_ns"):
                if role is Role.SHM and key != "size":
                    continue
                with self.subTest(role=role, key=key):
                    changed = change(self.new, role, **{key: 1024})
                    with self.assertRaisesRegex(Rejected, "object_changed"):
                        compare(self.old, changed, changed)

    def test_current_window_has_no_exceptions(self):
        for end in (observation(boot=3, device=11), observation(boot=2, device=12),
                    change(self.new, Role.SHM, ctime_ns=500),
                    change(self.new, Role.HOME, nlink=4),
                    change(self.new, Role.ROOT, inode=200, file_id=200),
                    replace(self.new, installed_tree_sha256=digest(b"other")),
                    replace(self.new, wal_sha256=digest(b"x" * 4096))):
            with self.assertRaisesRegex(Rejected, "window_changed"):
                compare(self.old, self.new, end)


if __name__ == "__main__":
    unittest.main()
