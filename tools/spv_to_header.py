#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Convert a compiled SPIR-V binary into a deterministic C++17 header array."""
import struct
import sys
from pathlib import Path

def main() -> int:
    if len(sys.argv) != 4:
        print("Usage: spv_to_header.py <input.spv> <output.hpp> <symbol_name>", file=sys.stderr)
        return 2
    spv_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])
    sym = sys.argv[3]
    data = spv_path.read_bytes()
    if len(data) % 4 != 0:
        raise ValueError(f"SPIR-V length {len(data)} is not a multiple of 4")
    words = struct.unpack(f"<{len(data) // 4}I", data)
    lines = [
        "// SPDX-License-Identifier: Apache-2.0",
        "// Auto-generated from native/lumen/shaders/ via glslc (-O --target-env=vulkan1.1).",
        "#pragma once",
        "#include <cstdint>",
        "#include <cstddef>",
        "namespace eidolith::lumen {",
        f"inline constexpr uint32_t {sym}[] = {{",
    ]
    for i in range(0, len(words), 8):
        chunk = ", ".join(f"0x{w:08x}u" for w in words[i:i + 8])
        lines.append(f"    {chunk},")
    lines.extend([
        "};",
        f"inline constexpr size_t {sym}SizeBytes = sizeof({sym});",
        "} // namespace eidolith::lumen",
        "",
    ])
    out_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {out_path} ({len(data)} bytes, {len(words)} words)")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
