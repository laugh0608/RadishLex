"""Darwin metadata for IMK acceptance. Never print machine identifiers."""
from __future__ import annotations

import ctypes
import os
import plistlib
import struct
import subprocess
import sys
from dataclasses import dataclass
from uuid import UUID
from xml.parsers.expat import ExpatError

from restart_identity import Rejected, require

# Darwin <sys/attr.h>. getattrlist fields are packed to 4-byte alignment.
RETURNED = 0x80000000
CREATED = 0x00000200
FILE_ID = 0x02000000
VOL_INFO = 0x80000000
VOL_CAPABILITIES = 0x00020000
VOL_UUID = 0x00040000
PERSISTENT_IDS = 0x00000001
IDS_64BIT = 0x00020000
HEADER = struct.Struct("=6I")  # total length and returned attribute_set_t
VOLUME = struct.Struct("=8I16s")  # capabilities[4], valid[4], uuid_t
OBJECT = struct.Struct("=qqQ")  # creation timespec, file ID
DATA_MOUNT = "/System/Volumes/Data"


@dataclass(frozen=True, repr=False)
class Volume:
    uuid: UUID
    device: int


@dataclass(frozen=True, repr=False)
class Attributes:
    volume: UUID
    birth_ns: int
    file_id: int


def _attributes(fd: int, common: int, volume: int, layout: struct.Struct) -> tuple:
    require(sys.platform == "darwin" and sys.maxsize == 2**63 - 1, "darwin_64_required")
    # ATTR_VOL_INFO selects a volume request but is absent from the returned mask.
    request = struct.pack("=HH5I", 5, 0, common | RETURNED,
                          volume | VOL_INFO if volume else 0, 0, 0, 0)
    output = ctypes.create_string_buffer(HEADER.size + layout.size)
    query = ctypes.CDLL(None).fgetattrlist
    query.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p,
                      ctypes.c_size_t, ctypes.c_uint]
    require(query(fd, request, output, len(output), 0) == 0, "attribute_query")
    require(HEADER.unpack_from(output) == (len(output), common | RETURNED, volume, 0, 0, 0),
            "attribute_response")
    return layout.unpack_from(output, HEADER.size)


def read_attributes(fd: int) -> Attributes:
    before = os.fstat(fd)
    fields = _attributes(fd, 0, VOL_CAPABILITIES | VOL_UUID, VOLUME)
    required = PERSISTENT_IDS | IDS_64BIT
    require(fields[0] & fields[4] & required == required, "volume_capabilities")
    volume = UUID(bytes=fields[8])
    require(volume.int != 0, "volume_uuid")
    seconds, nanos, file_id = _attributes(fd, CREATED | FILE_ID, 0, OBJECT)
    require(seconds > 0 and 0 <= nanos < 10**9, "creation_time")
    require(file_id == before.st_ino and file_id > 0, "file_id_mismatch")
    require(version(before) == version(os.fstat(fd)), "attributes_changed")
    return Attributes(volume, seconds * 10**9 + nanos, file_id)


def version(s: os.stat_result) -> tuple[int, ...]:
    # Never compare atime: read-only inspection itself may affect it.
    return (s.st_dev, s.st_ino, s.st_uid, s.st_gid, s.st_mode, s.st_flags,
            s.st_nlink, s.st_size, s.st_mtime_ns, s.st_ctime_ns)


def boot_session() -> UUID:
    require(sys.platform == "darwin", "darwin_required")
    query = ctypes.CDLL(None).sysctlbyname
    query.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_size_t),
                      ctypes.c_void_p, ctypes.c_size_t]
    output = ctypes.create_string_buffer(37)
    size = ctypes.c_size_t(len(output))
    require(query(b"kern.bootsessionuuid", output, ctypes.byref(size), None, 0) == 0
            and size.value == len(output) and output.raw[-1] == 0, "boot_query")
    try:
        boot = UUID(output.value.decode("ascii"))
    except ValueError:
        raise Rejected("boot_uuid") from None
    require(boot.int != 0, "boot_uuid")
    return boot


def data_volume() -> Volume:
    """Cross-check the live Data mount independently of the inspected paths."""
    require(sys.platform == "darwin", "darwin_required")
    try:
        before = os.stat(DATA_MOUNT, follow_symlinks=False)
        result = subprocess.run(
            ["/usr/sbin/diskutil", "info", "-plist", DATA_MOUNT],
            capture_output=True, stdin=subprocess.DEVNULL, timeout=8,
        )
        require(result.returncode == 0 and not result.stderr, "data_volume_query")
        info = plistlib.loads(result.stdout)
        require(type(info) is dict and info.get("MountPoint") == DATA_MOUNT
                and info.get("FilesystemType") == "apfs" and info.get("Internal") is True
                and info.get("APFSSnapshot") is False and info.get("WritableVolume") is True
                and type(info.get("VolumeUUID")) is str, "data_volume_properties")
        value = UUID(info["VolumeUUID"])
        after = os.stat(DATA_MOUNT, follow_symlinks=False)
        require(value.int != 0 and os.path.samestat(before, after), "data_volume_changed")
        return Volume(value, before.st_dev)
    except Rejected:
        raise
    except (OSError, subprocess.SubprocessError, ValueError, plistlib.InvalidFileException,
            ExpatError, OverflowError):
        raise Rejected("data_volume_query") from None
