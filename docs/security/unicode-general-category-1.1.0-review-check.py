#!/usr/bin/env python3
"""Reproduce the data/bounds checks accompanying the exact 1.1.0 source review.

Inputs are downloaded separately; this checker performs no network access and
does not execute the crate's build script or substitute for a native Rust test.
"""

import argparse
import bisect
import hashlib
import json
import re
import tarfile
from pathlib import Path


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verified(path, expected):
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == expected, f"checksum: {path.name}")
    return data


def check(artifact_dir):
    archive = artifact_dir / "unicode-general-category-1.1.0.crate"
    verified(archive, "0b993bddc193ae5bd0d623b49ec06ac3e9312875fdae725a975c51db1cc1677f")
    derived = verified(
        artifact_dir / "Unicode-16.0.0-DerivedGeneralCategory.txt",
        "7676ab755a41ef82108460238569e60ad65c191ddafe61b36c6765ec1353f293",
    ).decode()
    aliases = verified(
        artifact_dir / "Unicode-16.0.0-PropertyValueAliases.txt",
        "440fd3e5460b9bfe31da67b6f923992e1989d31fe2ed91e091c4b8f8e2620bf9",
    ).decode()
    with tarfile.open(archive) as package:
        members = package.getmembers()
        prefix = "unicode-general-category-1.1.0/"
        require(len({m.name for m in members}) == len(members), "duplicate member")
        for member in members:
            require(member.isfile(), f"non-file member: {member.name}")
            require(member.name.startswith(prefix), "unexpected archive prefix")
            require(".." not in Path(member.name).parts, "parent archive path")
        table = package.extractfile(prefix + "src/tables.rs").read().decode()
        library = package.extractfile(prefix + "src/lib.rs").read().decode()

    # Accept the entire generated file only as its reviewed enum and literal
    # range array. No executable suffix or unparsed table content is accepted.
    table = re.sub(r"(?m)//[^\n]*", "", table).strip()
    match = re.fullmatch(
        r"#\[non_exhaustive\]\s*"
        r"#\[derive\(Clone, Copy, Debug, Hash, Eq, PartialEq\)\]\s*"
        r"pub enum GeneralCategory \{(?P<variants>[^{}]+)\}\s*"
        r"#\[allow\(dead_code\)\]\s*"
        r"pub const GENERAL_CATEGORY: &'static \[\(u32, u32, GeneralCategory\)\]"
        r" = &\[(?P<ranges>.*)\];",
        table,
        re.DOTALL,
    )
    require(match is not None, "generated-file grammar")
    variants_text = match.group("variants")
    require(re.fullmatch(r"(?:\s*[A-Za-z]+,)+\s*", variants_text), "enum grammar")
    variants = re.findall(r"([A-Za-z]+),", variants_text)
    require(len(variants) == len(set(variants)) == 30, "category variants")
    abbreviations = dict(re.findall(r'GeneralCategory::(\w+) => "(\w+)"', library))
    require(set(abbreviations) == set(variants), "abbreviation coverage")
    official_aliases = {}
    for line in aliases.splitlines():
        fields = [x.strip() for x in line.split("#", 1)[0].split(";")]
        if len(fields) >= 3 and fields[0] == "gc":
            official_aliases[fields[2].replace("_", "")] = fields[1]
    for variant in variants:
        require(abbreviations[variant] == official_aliases[variant], "category alias")

    ranges = []
    for line in match.group("ranges").splitlines():
        if not line.strip():
            continue
        row = re.fullmatch(r"\s*\((\d+), (\d+), GeneralCategory::([A-Za-z]+)\),", line)
        require(row is not None, "range grammar")
        start, end, category = int(row[1]), int(row[2]), row[3]
        require(category in variants, "unknown category")
        require(0 <= start <= end < 0x110000, "range bounds")
        require(start == (ranges[-1][1] + 1 if ranges else 0), "range continuity")
        ranges.append((start, end, category))
    require(ranges[-1][1] == 0x10FFFF, "complete code-point coverage")

    # The UCD file groups by category, independently of the crate's sorted
    # ranges. Reject overlap, unparsed records and missing code points.
    reference = [None] * 0x110000
    reference_ranges = 0
    for line in derived.splitlines():
        record = line.split("#", 1)[0].strip()
        if not record:
            continue
        row = re.fullmatch(r"([0-9A-F]+)(?:\.\.([0-9A-F]+))?\s*;\s*(\w+)", record)
        require(row is not None, "Unicode reference grammar")
        start, end, category = int(row[1], 16), int(row[2] or row[1], 16), row[3]
        require(0 <= start <= end < len(reference), "Unicode reference bounds")
        for codepoint in range(start, end + 1):
            require(reference[codepoint] is None, "Unicode reference overlap")
            reference[codepoint] = category
        reference_ranges += 1
    require(None not in reference, "Unicode reference gap")
    for start, end, category in ranges:
        require(all(reference[p] == abbreviations[category] for p in range(start, end + 1)),
                f"Unicode category mismatch at range {start:X}..{end:X}")

    # Model compile_table's final inclusive iteration and previous-block flush.
    # Exact Rust source is reviewed separately; this is not its execution.
    starts = [row[0] for row in ranges]
    block_size = 256
    last_index = block_size - 1
    shift = last_index.bit_count()
    last_codepoint = ranges[-1][1]
    sentinel = (last_codepoint & ~last_index) + block_size
    blocks = []
    block_addresses = []
    addresses = []
    offsets = []
    block = ["Unassigned"] * block_size
    for codepoint in range(ranges[0][0], sentinel + 1):
        row = ranges[bisect.bisect_right(starts, codepoint) - 1]
        category = row[2] if codepoint <= row[1] else "PrivateUse"
        address = max((codepoint >> shift) - 1, 0) << shift
        if codepoint != 0 and (codepoint & last_index) == 0:
            if block in blocks:
                index = blocks.index(block)
            else:
                index = len(blocks)
                blocks.append(block.copy())
                block_addresses.append(address)
            addresses.append(address)
            offsets.append(index * block_size)
            block = ["Unassigned"] * block_size
        block[codepoint & last_index] = category

    require(addresses == list(range(0, last_codepoint + 1, block_size)), "block coverage")
    require(len(set(block_addresses)) == len(block_addresses), "block identifier collision")
    require(max(offsets) <= 0xFFFF, "u16 block offset overflow")
    flat = [category for block in blocks for category in block]
    scalar_count = 0
    maximum_index = 0
    for codepoint in range(0x110000):
        offset_index = codepoint >> shift
        require(offset_index < len(offsets), "offset index bounds")
        index = offsets[offset_index] + (codepoint & last_index)
        require(index < len(flat), "category index bounds")
        require(abbreviations[flat[index]] == reference[codepoint], "compiled category mismatch")
        maximum_index = max(maximum_index, index)
        scalar_count += not (0xD800 <= codepoint <= 0xDFFF)

    return {
        "archive_members": len(members),
        "categories": len(variants),
        "crate_ranges": len(ranges),
        "reference_ranges": reference_ranges,
        "codepoints_checked": len(reference),
        "valid_scalars_checked": scalar_count,
        "block_size": block_size,
        "block_offset_count": len(offsets),
        "unique_blocks": len(blocks),
        "category_entries": len(flat),
        "maximum_block_offset": max(offsets),
        "maximum_category_index": maximum_index,
        "status": "all data and model bounds checks passed",
        "native_rust_execution": False,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact_dir", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.artifact_dir), indent=2))
