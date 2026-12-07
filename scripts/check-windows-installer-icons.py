"""Compare the embedded Windows installer and application icons with the project ICO."""
import argparse
from contextlib import contextmanager
import ctypes
from mmap import ACCESS_READ, mmap
from pathlib import Path
from struct import unpack_from


def ico_frames(data):
    reserved, kind, count = unpack_from("<HHH", data)
    if (reserved, kind) != (0, 1) or not count:
        raise ValueError("Expected a nonempty Windows ICO.")
    frames = set()
    for index in range(count):
        width, height, _, _, _, bits, size, start = unpack_from("<BBBBHHII", data, 6 + 16 * index)
        frames.add((width or 256, height or 256, bits, data[start:start + size]))
    return frames


def pe_icon_groups(path):
    with path.open("rb") as stream, mmap(stream.fileno(), 0, access=ACCESS_READ) as data:
        pe = unpack_from("<I", data, 0x3C)[0]
        if data[pe:pe + 4] != b"PE\x00\x00":
            raise ValueError(f"{path} is not a Windows executable.")
        section_count = unpack_from("<H", data, pe + 6)[0]
        optional_size = unpack_from("<H", data, pe + 20)[0]
        optional = pe + 24
        directory = optional + (112 if unpack_from("<H", data, optional)[0] == 0x20B else 96)
        resource_rva = unpack_from("<I", data, directory + 16)[0]
        sections = [
            unpack_from("<IIII", data, optional + optional_size + index * 40 + 8)
            for index in range(section_count)
        ]

        def offset(rva):
            for virtual_size, address, raw_size, pointer in sections:
                if address <= rva < address + max(virtual_size, raw_size):
                    return pointer + rva - address
            raise ValueError(f"Invalid resource address in {path}.")

        base = offset(resource_rva)

        def resource_entries(relative):
            named, count = unpack_from("<HH", data, base + relative + 12)
            return [
                unpack_from("<II", data, base + relative + 16 + index * 8)
                for index in range(named + count)
            ]

        resources = {}
        for kind, directory in resource_entries(0):
            if kind not in (3, 14):  # RT_ICON and RT_GROUP_ICON
                continue
            for name, children in resource_entries(directory & 0x7FFFFFFF):
                for language, descriptor in resource_entries(children & 0x7FFFFFFF):
                    rva, size = unpack_from("<II", data, base + descriptor)
                    start = offset(rva)
                    resources[kind, name, language] = data[start:start + size]

        for (kind, _, language), group in resources.items():
            if kind != 14:
                continue
            frames = set()
            count = unpack_from("<H", group, 4)[0]
            for index in range(count):
                width, height, _, _, _, bits, size, name = unpack_from("<BBBBHHIH", group, 6 + index * 14)
                frame = resources[3, name, language]
                if len(frame) != size:
                    raise ValueError(f"Invalid icon resource length in {path}.")
                frames.add((width or 256, height or 256, bits, frame))
            yield frames


def read_msi_product_icon(path):
    api = ctypes.WinDLL("msi")
    uint = ctypes.c_uint
    out_uint = ctypes.POINTER(uint)
    text = ctypes.c_wchar_p

    def bind(name, *args):
        fn = getattr(api, name)
        fn.argtypes = args
        fn.restype = uint
        return fn

    open_database = bind("MsiOpenDatabaseW", text, text, out_uint)
    open_view = bind("MsiDatabaseOpenViewW", uint, text, out_uint)
    execute = bind("MsiViewExecute", uint, uint)
    fetch = bind("MsiViewFetch", uint, out_uint)
    get_string = bind("MsiRecordGetStringW", uint, uint, text, out_uint)
    data_size = bind("MsiRecordDataSize", uint, uint)
    read_stream = bind("MsiRecordReadStream", uint, uint, ctypes.c_void_p, out_uint)
    close = bind("MsiCloseHandle", uint)

    def check(result):
        if result:
            raise ValueError(f"MSI icon query failed for {path} (Windows error {result}).")

    @contextmanager
    def handle(fn, *args):
        value = uint()
        check(fn(*args, ctypes.byref(value)))
        try:
            yield value
        finally:
            close(value)

    @contextmanager
    def record(database, sql):
        with handle(open_view, database, sql) as view:
            check(execute(view, 0))
            with handle(fetch, view) as result:
                yield result

    with handle(open_database, str(path.resolve()), None) as database:
        with record(database, "SELECT `Value` FROM `Property` WHERE `Property` = 'ARPPRODUCTICON'") as property_row:
            name = ctypes.create_unicode_buffer(256)
            length = uint(len(name))
            check(get_string(property_row, 1, name, ctypes.byref(length)))
            escaped_name = name.value.replace("'", "''")
        with record(database, f"SELECT `Data` FROM `Icon` WHERE `Name` = '{escaped_name}'") as icon_row:
            length = uint(data_size(icon_row, 1))
            payload = ctypes.create_string_buffer(length.value)
            check(read_stream(icon_row, 1, payload, ctypes.byref(length)))
            return payload.raw[:length.value]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ico", type=Path, default=Path("src-tauri/icons/icon.ico"))
    parser.add_argument("--msi", type=Path)
    parser.add_argument("executables", nargs="*", type=Path)
    args = parser.parse_args()
    if not args.msi and not args.executables:
        parser.error("Supply an MSI or at least one executable.")
    source = args.ico.read_bytes()
    expected = ico_frames(source)
    for executable in args.executables:
        groups = list(pe_icon_groups(executable))
        if not groups or any(group != expected for group in groups):
            raise ValueError(f"Embedded executable icons differ from {args.ico}: {executable}")
        print(f"Verified executable icons: {executable.name}")
    if args.msi:
        if read_msi_product_icon(args.msi) != source:
            raise ValueError(f"MSI product icon differs from {args.ico}: {args.msi}")
        print(f"Verified MSI product icon: {args.msi.name}")


if __name__ == "__main__":
    main()
