#!/usr/bin/env python3
"""Generate the F-07 entry-name encoding corpus.

The fixtures are intentionally built byte by byte instead of through a ZIP
library: Python's zipfile always writes UTF-8 flagged names for non-ASCII
input, while this corpus needs legacy (unflagged) raw name bytes for GBK,
GB18030, Big5, Shift_JIS, EUC-KR and CP437, mixed with flagged UTF-8 names.

Run from the repository root:

    python scripts/gen-encoding-fixtures.py

Outputs (checked into git):
    tests/fixtures/encoding/manifest.tsv
    tests/fixtures/encoding/zip/*.zip
    tests/fixtures/encoding/tar/*.tar
    tests/fixtures/encoding/README.md

manifest.tsv columns (tab separated):
    archive   path relative to tests/fixtures/encoding, e.g. zip/gbk_mixed.zip
    encoding  encoding label that must decode the legacy names (utf-8, cp437,
              gbk, gb18030, big5, shift_jis, euc-kr)
    source    expected automatic-mode source: flag | utf8 | legacy
              ("legacy" = chardetng automatic detection or CP437 fallback)
    hard      1 when automatic detection is allowed to miss this entry
              (deliberately short legacy names), 0 when it must be exact
    name      expected display name (UTF-8)

Every entry's payload is "content of <expected name>\\n" encoded as UTF-8, so
tests can verify that decoding names never alters entry bytes.
"""

from __future__ import annotations

import os
import shutil
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "tests", "fixtures", "encoding")

GBK_NAMES = [
    "项目报告-2026年第一季度.docx",
    "会议纪要_0315.txt",
    "设计文档/接口说明.md",
    "数据表_销售统计.xlsx",
    "源代码/主程序入口.rs",
    "测试用例清单.csv",
    "发布说明.txt",
    "预算明细表.xlsx",
]

GBK_SHORT_NAMES = [
    "合同.txt",
    "发票.pdf",
    "报表.xlsx",
    "日志.txt",
    "配置.json",
    "备份.zip",
    "说明.md",
    "模板.docx",
    "方案.docx",
    "名单.csv",
]

GB18030_NAMES = [
    "\U00020000研究资料.txt",
    "\U00020001测试记录.txt",
    "民族文字\U00020BB7.json",
    "古籍目录\U0002A6A5.csv",
    "报告\U0001F600最终版.docx",
    "生僻字\U00020000\U00020001表.xlsx",
    "说明文档.txt",
    "数据清单.csv",
]

BIG5_NAMES = [
    "專案報告-2026年.docx",
    "會議紀錄.txt",
    "設計文件/介面說明.md",
    "資料表_銷售統計.xlsx",
    "繁體中文測試檔.csv",
    "發布說明.txt",
    "預算明細表.xlsx",
    "測試案例清單.txt",
]

SHIFT_JIS_NAMES = [
    "日本語の資料.txt",
    "会議議事録_2026.docx",
    "設計書/システム構成.md",
    "プロジェクト計画書.xlsx",
    "テストケース一覧.csv",
    "リリースノート.txt",
    "予算管理表.xlsx",
    "ユーザーマニュアル.pdf",
]

EUC_KR_NAMES = [
    "프로젝트 보고서.docx",
    "회의록_2026.txt",
    "설계문서/인터페이스.md",
    "데이터시트.xlsx",
    "테스트케이스.csv",
    "릴리스노트.txt",
    "예산관리표.xlsx",
    "사용자설명서.pdf",
]

CP437_NAMES = [
    "café-résumé.txt",
    "über-notes.md",
    "naïve-plan.txt",
    "español-guía.txt",
    "résumé/café.txt",
    "garçon.txt",
    "señor.txt",
    "crème-brûlée.txt",
]

# Second wave of realistic names per encoding: different words and longer
# mixed ASCII/CJK paths, so accuracy is measured on more than one archive.
GBK_EXTRA_NAMES = [
    "财务季度报表2026.xlsx",
    "客户联系名单.csv",
    "产品需求说明书.docx",
    "系统部署手册.pdf",
    "接口文档_v2.md",
    "数据库设计说明.sql",
    "用户操作指南.html",
    "异常处理流程.txt",
    "版本更新记录.log",
    "销售合同模板.docx",
    "库存盘点表.xlsx",
    "质量检验报告.pdf",
]

BIG5_EXTRA_NAMES = [
    "財務季度報表2026.xlsx",
    "客戶聯絡名單.csv",
    "產品需求說明書.docx",
    "系統部署手冊.pdf",
    "介面文件_v2.md",
    "資料庫設計說明.sql",
    "使用者操作指南.html",
    "異常處理流程.txt",
    "版本更新記錄.log",
    "銷售合約範本.docx",
    "庫存盤點表.xlsx",
    "品質檢驗報告.pdf",
]

SHIFT_JIS_EXTRA_NAMES = [
    "財務四半期報告2026.xlsx",
    "顧客連絡先リスト.csv",
    "製品要件定義書.docx",
    "システム運用マニュアル.pdf",
    "API仕様書_v2.md",
    "データベース設計書.sql",
    "操作ガイド.html",
    "障害対応手順.txt",
    "リリース履歴.log",
    "売買契約書テンプレート.docx",
    "在庫棚卸表.xlsx",
    "品質検査報告書.pdf",
]

EUC_KR_EXTRA_NAMES = [
    "재무분기보고서2026.xlsx",
    "고객연락처목록.csv",
    "제품요구사항명세서.docx",
    "시스템운영매뉴얼.pdf",
    "API명세서_v2.md",
    "데이터베이스설계서.sql",
    "사용자조작가이드.html",
    "장애대응절차.txt",
    "버전업데이트이력.log",
    "매매계약서양식.docx",
    "재고실사표.xlsx",
    "품질검사보고서.pdf",
]

CP437_EXTRA_NAMES = [
    "français-notes.txt",
    "português-guia.md",
    "deutsch-über.txt",
    "español-mañana.txt",
    "italiano-perché.txt",
    "nederlands-ë.txt",
    "dansk-æble.txt",
    "svenska-åäö.txt",
]

GB18030_EXTRA_NAMES = [
    "\U00020002季度财务分析.xlsx",
    "\U00020003会议纪要.txt",
    "\U0002A6A5古籍校勘记.md",
    "\U00020BB7野家菜单.docx",
    "扩展\U00020000字符集.csv",
    "\U00020001测试计划.pdf",
]

UTF8_NAMES = [
    "中文文件.txt",
    "日本語のファイル.md",
    "한국어.txt",
    "café.txt",
    "résumé.pdf",
    "Ελληνικά.txt",
    "Русский.txt",
    "emoji\U0001F600.txt",
]

UTF8_UNFLAGGED_NAMES = [
    "报告说明.txt",
    "测试文件.md",
    "설명서.txt",
    "über.txt",
    "naïve.txt",
    "中文路径/子文件.txt",
    "Ελληνικά.md",
    "日本語.txt",
]

# The mixed ZIP keeps flagged UTF-8 entries next to unflagged legacy GBK ones:
# automatic detection must run over the legacy subset only, and the flagged
# entries must stay UTF-8 even when a manual GBK override is requested.
MIXED_ZIP_FLAGGED = ["报告说明.txt", "最终版.docx", "日本語資料.md"]
MIXED_GBK_LEGACY = [
    "会议纪要_2026.txt",
    "数据统计表.xlsx",
    "项目计划书.docx",
    "测试报告最终版.pdf",
    "预算明细表.xlsx",
    "源代码说明.md",
]

MIXED_TAR_PAX = ["报告说明.txt", "最终版.docx", "日本語資料.md"]


def payload(name: str) -> bytes:
    return ("content of " + name + "\n").encode("utf-8")


def legacy(encoding: str, name: str, allow_utf8: bool = False) -> bytes:
    raw = name.encode(encoding)
    # Rule 2 of the F-07 spec gives valid UTF-8 bytes priority over legacy
    # detection, so a legacy fixture name must not accidentally be valid UTF-8.
    # `allow_utf8` is only for the deliberate collision hard case.
    try:
        raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw
    if allow_utf8:
        return raw
    raise AssertionError(f"{name!r} encoded as {encoding} is accidentally valid UTF-8: {raw!r}")


# ---------------------------------------------------------------------------
# ZIP writer (stored entries, explicit general-purpose flags)
# ---------------------------------------------------------------------------

def make_zip(path: str, entries: list[tuple[bytes, int, bytes]]) -> None:
    local = bytearray()
    central = bytearray()
    offset = 0
    for raw_name, flags, data in entries:
        crc = zlib.crc32(data) & 0xFFFFFFFF
        size = len(data)
        name_len = len(raw_name)
        assert name_len < 0xFFFF and size < 0xFFFFFFFF
        local += struct.pack(
            "<IHHHHHIIIHH",
            0x04034B50,  # local file header
            20,          # version needed
            flags,
            0,           # stored
            0,           # time
            0x21,        # date: 1980-01-01
            crc,
            size,
            size,
            name_len,
            0,           # extra length
        )
        local += raw_name
        local += data
        central += struct.pack(
            "<IHHHHHHIIIHHHHHII",
            0x02014B50,  # central directory header
            20,          # version made by
            20,          # version needed
            flags,
            0,           # stored
            0,           # time
            0x21,        # date
            crc,
            size,
            size,
            name_len,
            0,           # extra length
            0,           # comment length
            0,           # disk number
            0,           # internal attributes
            0,           # external attributes
            offset,
        )
        central += raw_name
        offset += len(local) - (offset if False else 0)  # placeholder, recomputed below
        offset = len(local)
    eocd = struct.pack(
        "<IHHHHIIH",
        0x06054B50,  # end of central directory
        0,
        0,
        len(entries),
        len(entries),
        len(central),
        len(local),
        0,
    )
    with open(path, "wb") as handle:
        handle.write(local)
        handle.write(central)
        handle.write(eocd)


def zip_fixture(family: str, encoding: str, names: list[str]) -> tuple[str, list[tuple[str, str, str, str]]]:
    """One archive of legacy (unflagged) names in `encoding`."""
    entries = [(legacy(encoding, name), 0, payload(name)) for name in names]
    rel = f"zip/{family}.zip"
    make_zip(os.path.join(OUT, rel), entries)
    return rel, [(encoding, "legacy", "0", name) for name in names]


def zip_utf8_fixture(family: str, flagged: bool, names: list[str]):
    flags = 0x0800 if flagged else 0
    entries = [(name.encode("utf-8"), flags, payload(name)) for name in names]
    rel = f"zip/{family}.zip"
    make_zip(os.path.join(OUT, rel), entries)
    source = "flag" if flagged else "utf8"
    return rel, [("utf-8", source, "0", name) for name in names]


def zip_mixed_fixture():
    entries = []
    rows = []
    for name in MIXED_ZIP_FLAGGED:
        entries.append((name.encode("utf-8"), 0x0800, payload(name)))
        rows.append(("utf-8", "flag", "0", name))
    for name in MIXED_GBK_LEGACY:
        entries.append((legacy("gbk", name), 0, payload(name)))
        rows.append(("gbk", "legacy", "0", name))
    rel = "zip/mixed_flagged_and_legacy.zip"
    make_zip(os.path.join(OUT, rel), entries)
    return rel, rows


# ---------------------------------------------------------------------------
# TAR writer (POSIX ustar, optional PAX `path` records)
# ---------------------------------------------------------------------------

def tar_header(name_bytes: bytes, data: bytes, typeflag: bytes = b"0") -> bytes:
    header = bytearray(512)
    assert len(name_bytes) <= 100, name_bytes
    header[0:len(name_bytes)] = name_bytes
    header[100:108] = b"0000644\x00"
    header[108:116] = b"0000000\x00"
    header[116:124] = b"0000000\x00"
    header[124:136] = f"{len(data):011o}\x00".encode("ascii")
    header[136:148] = b"00000000000\x00"
    header[148:156] = b"        "
    header[156:157] = typeflag
    header[257:263] = b"ustar\x00"
    header[263:265] = b"00"
    checksum = sum(header)
    header[148:156] = f"{checksum:06o}\x00 ".encode("ascii")
    padded = data + b"\x00" * ((512 - len(data) % 512) % 512)
    return bytes(header) + padded


def pax_record(path: str) -> bytes:
    body = ("path=" + path + "\n").encode("utf-8")
    # length includes the decimal length field itself; iterate to a fixed point
    length = len(body)
    while True:
        record = f"{length} ".encode("ascii") + body
        if len(record) == length:
            return record
        length = len(record)


def tar_fixture(family: str, encoding: str, names: list[str]):
    rel = f"tar/{family}.tar"
    blocks = bytearray()
    rows = []
    for name in names:
        data = payload(name)
        blocks += tar_header(legacy(encoding, name), data)
        rows.append((encoding, "legacy", "0", name))
    blocks += b"\x00" * 1024
    with open(os.path.join(OUT, rel), "wb") as handle:
        handle.write(blocks)
    return rel, rows


def tar_utf8_fixture(family: str, names: list[str]):
    rel = f"tar/{family}.tar"
    blocks = bytearray()
    rows = []
    for name in names:
        blocks += tar_header(name.encode("utf-8"), payload(name))
        rows.append(("utf-8", "utf8", "0", name))
    blocks += b"\x00" * 1024
    with open(os.path.join(OUT, rel), "wb") as handle:
        handle.write(blocks)
    return rel, rows


def tar_pax_fixture(family: str, names: list[str]):
    rel = f"tar/{family}.tar"
    blocks = bytearray()
    rows = []
    for index, name in enumerate(names):
        record = pax_record(name)
        blocks += tar_header(f"PaxHeaders/{index:03d}".encode("ascii"), record, b"x")
        # The ustar header keeps an ASCII fallback name; PAX `path` wins.
        blocks += tar_header(f"fallback-{index}.txt".encode("ascii"), payload(name))
        rows.append(("utf-8", "utf8", "0", name))
    blocks += b"\x00" * 1024
    with open(os.path.join(OUT, rel), "wb") as handle:
        handle.write(blocks)
    return rel, rows


def tar_mixed_fixture():
    rel = "tar/mixed_pax_and_legacy.tar"
    blocks = bytearray()
    rows = []
    for index, name in enumerate(MIXED_TAR_PAX):
        blocks += tar_header(f"PaxHeaders/{index:03d}".encode("ascii"), pax_record(name), b"x")
        blocks += tar_header(f"fallback-{index}.txt".encode("ascii"), payload(name))
        rows.append(("utf-8", "utf8", "0", name))
    for name in MIXED_GBK_LEGACY:
        blocks += tar_header(legacy("gbk", name), payload(name))
        rows.append(("gbk", "legacy", "0", name))
    blocks += b"\x00" * 1024
    with open(os.path.join(OUT, rel), "wb") as handle:
        handle.write(blocks)
    return rel, rows


# ---------------------------------------------------------------------------
# Corpus
# ---------------------------------------------------------------------------

def main() -> None:
    for sub in ("zip", "tar"):
        target = os.path.join(OUT, sub)
        if os.path.isdir(target):
            shutil.rmtree(target)
        os.makedirs(target, exist_ok=True)

    fixtures = []
    # ZIP: realistic archives with many names per encoding.
    fixtures.append(zip_fixture("gbk_mixed", "gbk", GBK_NAMES))
    fixtures.append(zip_fixture("gbk_short_names", "gbk", GBK_SHORT_NAMES))
    fixtures.append(zip_fixture("gb18030_names", "gb18030", GB18030_NAMES))
    fixtures.append(zip_fixture("big5_names", "big5", BIG5_NAMES))
    fixtures.append(zip_fixture("shift_jis_names", "shift_jis", SHIFT_JIS_NAMES))
    fixtures.append(zip_fixture("euc_kr_names", "euc-kr", EUC_KR_NAMES))
    fixtures.append(zip_fixture("cp437_names", "cp437", CP437_NAMES))
    fixtures.append(zip_utf8_fixture("utf8_flagged", True, UTF8_NAMES))
    fixtures.append(zip_utf8_fixture("utf8_unflagged", False, UTF8_UNFLAGGED_NAMES))
    fixtures.append(zip_mixed_fixture())
    # ZIP: second wave of realistic names per encoding.
    fixtures.append(zip_fixture("gbk_extra", "gbk", GBK_EXTRA_NAMES))
    fixtures.append(zip_fixture("gb18030_extra", "gb18030", GB18030_EXTRA_NAMES))
    fixtures.append(zip_fixture("big5_extra", "big5", BIG5_EXTRA_NAMES))
    fixtures.append(zip_fixture("shift_jis_extra", "shift_jis", SHIFT_JIS_EXTRA_NAMES))
    fixtures.append(zip_fixture("euc_kr_extra", "euc-kr", EUC_KR_EXTRA_NAMES))
    fixtures.append(zip_fixture("cp437_extra", "cp437", CP437_EXTRA_NAMES))
    # ZIP: deliberately hard single short legacy names (accuracy budget).
    fixtures.append((
        "zip/gbk_hard.zip",
        zip_short("zip/gbk_hard.zip", "gbk", "中.txt", "1", payload),
    ))
    fixtures.append((
        "zip/big5_hard.zip",
        zip_short("zip/big5_hard.zip", "big5", "中.txt", "1", payload),
    ))
    fixtures.append((
        "zip/shift_jis_hard.zip",
        zip_short("zip/shift_jis_hard.zip", "shift_jis", "あ.txt", "1", payload),
    ))
    fixtures.append((
        "zip/gb18030_hard.zip",
        zip_short("zip/gb18030_hard.zip", "gb18030", "\U00020000.txt", "1", payload),
    ))
    # Single CP437 name: chardetng is not confident, so CP437 fallback applies
    # and the name is still exact (exercises the threshold/fallback path).
    fixtures.append((
        "zip/cp437_short.zip",
        zip_short("zip/cp437_short.zip", "cp437", "é.txt", "0", payload),
    ))
    # GBK bytes that happen to be valid UTF-8: rule 2 classifies such names as
    # UTF-8 without a flag, so this single-name archive is a known hard miss
    # that a manual GBK override corrects.
    fixtures.append((
        "zip/gbk_valid_utf8_collision.zip",
        zip_short("zip/gbk_valid_utf8_collision.zip", "gbk", "图纸.dwg", "1", payload),
    ))

    # TAR: realistic archives with many legacy names per encoding.
    fixtures.append(tar_fixture("gbk_mixed", "gbk", GBK_NAMES))
    fixtures.append(tar_fixture("gb18030_names", "gb18030", GB18030_NAMES))
    fixtures.append(tar_fixture("big5_names", "big5", BIG5_NAMES))
    fixtures.append(tar_fixture("shift_jis_names", "shift_jis", SHIFT_JIS_NAMES))
    fixtures.append(tar_fixture("euc_kr_names", "euc-kr", EUC_KR_NAMES))
    fixtures.append(tar_fixture("cp437_names", "cp437", CP437_NAMES))
    fixtures.append(tar_utf8_fixture("utf8_unflagged", UTF8_UNFLAGGED_NAMES))
    fixtures.append(tar_pax_fixture("utf8_pax", UTF8_NAMES[:4]))
    fixtures.append(tar_mixed_fixture())
    # TAR: second wave of realistic names per encoding.
    fixtures.append(tar_fixture("gbk_extra", "gbk", GBK_EXTRA_NAMES))
    fixtures.append(tar_fixture("gb18030_extra", "gb18030", GB18030_EXTRA_NAMES))
    fixtures.append(tar_fixture("big5_extra", "big5", BIG5_EXTRA_NAMES))
    fixtures.append(tar_fixture("shift_jis_extra", "shift_jis", SHIFT_JIS_EXTRA_NAMES))
    fixtures.append(tar_fixture("euc_kr_extra", "euc-kr", EUC_KR_EXTRA_NAMES))
    fixtures.append(tar_fixture("cp437_extra", "cp437", CP437_EXTRA_NAMES))
    # TAR: hard single short legacy names.
    fixtures.append((
        "tar/gbk_hard.tar",
        tar_short("tar/gbk_hard.tar", "gbk", "中.txt", "1", payload),
    ))
    fixtures.append((
        "tar/big5_hard.tar",
        tar_short("tar/big5_hard.tar", "big5", "中.txt", "1", payload),
    ))
    fixtures.append((
        "tar/shift_jis_hard.tar",
        tar_short("tar/shift_jis_hard.tar", "shift_jis", "あ.txt", "1", payload),
    ))

    lines = ["archive\tencoding\tsource\thard\tname"]
    total = 0
    hard = 0
    for archive, rows in fixtures:
        for encoding, source, is_hard, name in rows:
            assert "\t" not in name and "\n" not in name
            lines.append(f"{archive}\t{encoding}\t{source}\t{is_hard}\t{name}")
            total += 1
            hard += is_hard == "1"
    with open(os.path.join(OUT, "manifest.tsv"), "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(lines) + "\n")

    readme = "\n".join([
        "# Entry-name encoding corpus (F-07)",
        "",
        "Generated by `python scripts/gen-encoding-fixtures.py`; do not edit by hand.",
        "",
        "`manifest.tsv` lists every entry of every archive: the encoding label that",
        "must decode its legacy name, the expected automatic-mode source, whether",
        "automatic detection is allowed to miss it (`hard`), and the expected",
        "display name. Entry payloads are `content of <expected name>\\n` (UTF-8).",
        "",
        f"Archives: {len(fixtures)}; entries: {total} (hard single-name entries: {hard}).",
        "",
        "Coverage: GBK, GB18030 (including 4-byte supplementary characters), Big5,",
        "CP437, Shift_JIS, EUC-KR and UTF-8 (flagged, unflagged and PAX), with",
        "mixed flagged/legacy archives and single-entry hard cases. Hard rows are",
        "deliberately short legacy names (or a GBK name whose bytes are valid",
        "UTF-8 and therefore follow the UTF-8 priority rule); a manual override",
        "must still restore every one of them byte-for-byte.",
        "",
    ])
    with open(os.path.join(OUT, "README.md"), "w", encoding="utf-8", newline="\n") as handle:
        handle.write(readme)

    print(f"wrote {len(fixtures)} archives, {total} entries ({hard} hard) to {OUT}")


def zip_short(rel, encoding, name, hard, payload_fn):
    entries = [(legacy(encoding, name, allow_utf8=hard == "1"), 0, payload_fn(name))]
    make_zip(os.path.join(OUT, rel), entries)
    return [(encoding, "legacy", hard, name)]


def tar_short(rel, encoding, name, hard, payload_fn):
    blocks = bytearray()
    blocks += tar_header(legacy(encoding, name, allow_utf8=hard == "1"), payload_fn(name))
    blocks += b"\x00" * 1024
    with open(os.path.join(OUT, rel), "wb") as handle:
        handle.write(blocks)
    return [(encoding, "legacy", hard, name)]


if __name__ == "__main__":
    main()
