//! F-07 core name-encoding helpers: labels, detection threshold, candidate
//! filtering, GB18030 labelling, strict/lossy decoding and summary precedence.

use tuckvyn_core::{
    AUTO_CONFIDENCE_THRESHOLD, ArchPath, EncodingSummary, NameEncoding, NameEncodingSource,
    confidence_for, decode_cp437, decode_lossy, decode_strict, detect_legacy_names, encoding_for,
    has_gb18030_four_byte,
};

fn encode(encoding: &'static encoding_rs::Encoding, text: &str) -> Vec<u8> {
    let (bytes, _, had_errors) = encoding.encode(text);
    assert!(
        !had_errors,
        "{text:?} is not encodable as {}",
        encoding.name()
    );
    bytes.into_owned()
}

fn detect(
    names: &[&str],
    encoding: &'static encoding_rs::Encoding,
) -> Option<tuckvyn_core::EncodingGuess> {
    let raw: Vec<Vec<u8>> = names.iter().map(|name| encode(encoding, name)).collect();
    detect_legacy_names(raw.iter().map(|bytes| bytes.as_slice()))
}

#[test]
fn label_aliases_round_trip() {
    let cases: &[(&str, NameEncoding)] = &[
        ("UTF-8", NameEncoding::Utf8),
        ("utf8", NameEncoding::Utf8),
        ("unicode-1-1-utf-8", NameEncoding::Utf8),
        ("CP437", NameEncoding::Cp437),
        ("437", NameEncoding::Cp437),
        ("ibm437", NameEncoding::Cp437),
        ("GBK", NameEncoding::Gbk),
        ("gb2312", NameEncoding::Gbk),
        ("cp936", NameEncoding::Gbk),
        ("windows-936", NameEncoding::Gbk),
        ("GB18030", NameEncoding::Gb18030),
        ("cp54936", NameEncoding::Gb18030),
        ("Big5", NameEncoding::Big5),
        ("big5-hkscs", NameEncoding::Big5),
        ("cp950", NameEncoding::Big5),
        ("Shift_JIS", NameEncoding::ShiftJis),
        ("Shift-JIS", NameEncoding::ShiftJis),
        ("sjis", NameEncoding::ShiftJis),
        ("cp932", NameEncoding::ShiftJis),
        ("windows-31j", NameEncoding::ShiftJis),
        ("EUC-KR", NameEncoding::EucKr),
        ("euc_kr", NameEncoding::EucKr),
        ("cp949", NameEncoding::EucKr),
        ("ks_c_5601-1987", NameEncoding::EucKr),
    ];
    for (label, expected) in cases {
        assert_eq!(
            NameEncoding::from_label(label),
            Some(*expected),
            "label {label:?}"
        );
    }
    for label in [
        "",
        "  ",
        "auto",
        "utf-16",
        "latin1",
        "windows-1252",
        "rot13",
        "raw",
    ] {
        assert_eq!(
            NameEncoding::from_label(label),
            None,
            "label {label:?} must not be accepted"
        );
    }
    assert_eq!(NameEncoding::Utf8.name(), "UTF-8");
    assert_eq!(NameEncoding::Cp437.name(), "CP437");
    assert_eq!(NameEncoding::Gbk.name(), "GBK");
    assert_eq!(NameEncoding::Gb18030.name(), "GB18030");
    assert_eq!(NameEncoding::Big5.name(), "Big5");
    assert_eq!(NameEncoding::ShiftJis.name(), "Shift_JIS");
    assert_eq!(NameEncoding::EucKr.name(), "EUC-KR");
}

#[test]
fn confidence_schedule_and_threshold() {
    assert_eq!(AUTO_CONFIDENCE_THRESHOLD, 75);
    assert_eq!(confidence_for(0), 40);
    assert_eq!(confidence_for(1), 45);
    assert_eq!(confidence_for(2), 50);
    assert_eq!(confidence_for(6), 70);
    assert_eq!(confidence_for(7), 75);
    assert_eq!(confidence_for(10), 90);
    assert_eq!(confidence_for(11), 95);
    assert_eq!(confidence_for(12), 95);
    assert_eq!(confidence_for(usize::MAX), 95);
    // 0.75 on the 0..=100 scale: six non-ASCII characters stay below it, seven
    // reach it; chardetng's 0.99 style scores map the same way.
    assert!(confidence_for(6) < AUTO_CONFIDENCE_THRESHOLD);
    assert!(confidence_for(7) >= AUTO_CONFIDENCE_THRESHOLD);
}

#[test]
fn detection_needs_enough_evidence_from_a_candidate_encoding() {
    assert!(detect_legacy_names(std::iter::empty()).is_none());
    assert!(detect_legacy_names([b"readme.txt".as_slice(), b"docs/guide.md".as_slice()]).is_none());
    // One two-byte GBK name is too little evidence: the detector must reject it
    // rather than guess, so the caller falls back to CP437.
    assert!(detect(&["中.txt"], encoding_rs::GBK).is_none());
    assert!(detect(&["你好"], encoding_rs::GBK).is_none());
    // Accented CP437 names look like windows-1252/1250 to chardetng. Those are
    // not candidates; detection must decline instead of adopting them.
    assert!(
        detect_legacy_names([
            b"caf\x82-r\x82sum\x82.txt".as_slice(),
            b"\x81ber-notes.md".as_slice(),
            b"na\x8bve-plan.txt".as_slice(),
            b"espa\x96ol-gu\xa1a.txt".as_slice(),
        ])
        .is_none()
    );
    // Even a long run of CP437 box-drawing bytes that chardetng reads as GBK
    // stays below the confidence threshold: too few decoded characters (one
    // per two bytes) and the rule is characters, not bytes.
    let box_run = vec![0xB0u8; 12];
    let guess = detect_legacy_names([box_run.as_slice()]);
    assert!(
        guess.is_none()
            || guess
                .as_ref()
                .is_some_and(|g| g.confidence >= AUTO_CONFIDENCE_THRESHOLD),
        "an adopted guess must never sit below the threshold: {guess:?}"
    );
}

#[test]
fn multilingual_gbk_fixture_name_is_not_misread_as_big5() {
    // Legacy name bytes of Bandizip's multilingual TAR fixture: Chinese and
    // Japanese encoded as GBK plus a Greek word (`?` for the unrepresentable
    // byte). chardetng alone guesses Big5 for this stream; the plausibility
    // veto must recover GBK whether the name stands alone or sits among the
    // ASCII names of a real archive.
    let name: &[u8] = b"unicode-\xC4\xE3\xBA\xC3-\xCA\xC0\xBD\xE7-\xC8\xD5\xB1\xBE\xD5\x5A-\xA6\xA5\xA6\xCB\xA6\xCB\xA6\xC7\xA6\xCD\xA6\xC9\xA6\xCA?.txt";
    let expected = "unicode-你好-世界-日本語-Ελληνικ?.txt";
    assert_eq!(
        decode_strict(name, NameEncoding::Gbk).as_deref(),
        Some(expected)
    );

    let single = detect_legacy_names([name]).expect("GBK must be recovered");
    assert_eq!(single.name, NameEncoding::Gbk);
    assert_eq!(single.confidence, 95);

    let mut detector = tuckvyn_core::NameDetector::new();
    for raw in [b"hello.txt".as_slice(), name, b"big.bin".as_slice()] {
        detector.feed(raw);
    }
    let archive = detector.detect().expect("GBK must be recovered");
    assert_eq!(archive.name, NameEncoding::Gbk);
    assert_eq!(archive.confidence, 95);

    // The misread Big5 candidate is still strictly decodable, which is why
    // the detection needed an evidence-based veto rather than a decode error.
    assert!(decode_strict(name, NameEncoding::Big5).is_some());
}

#[test]
fn realistic_names_are_detected_for_every_candidate_encoding() {
    let cases: &[(&'static encoding_rs::Encoding, NameEncoding, &[&str])] = &[
        (
            encoding_rs::GBK,
            NameEncoding::Gbk,
            &[
                "项目报告-2026年第一季度.docx",
                "会议纪要_0315.txt",
                "设计文档/接口说明.md",
                "数据表_销售统计.xlsx",
                "源代码/主程序入口.rs",
                "测试用例清单.csv",
                "发布说明.txt",
                "预算明细表.xlsx",
            ],
        ),
        (
            encoding_rs::BIG5,
            NameEncoding::Big5,
            &[
                "專案報告-2026年.docx",
                "會議紀錄.txt",
                "設計文件/介面說明.md",
                "資料表_銷售統計.xlsx",
                "繁體中文測試檔.csv",
                "發布說明.txt",
                "預算明細表.xlsx",
                "測試案例清單.txt",
            ],
        ),
        (
            encoding_rs::SHIFT_JIS,
            NameEncoding::ShiftJis,
            &[
                "日本語の資料.txt",
                "会議議事録_2026.docx",
                "設計書/システム構成.md",
                "プロジェクト計画書.xlsx",
                "テストケース一覧.csv",
                "リリースノート.txt",
                "予算管理表.xlsx",
                "ユーザーマニュアル.pdf",
            ],
        ),
        (
            encoding_rs::EUC_KR,
            NameEncoding::EucKr,
            &[
                "프로젝트 보고서.docx",
                "회의록_2026.txt",
                "설계문서/인터페이스.md",
                "데이터시트.xlsx",
                "테스트케이스.csv",
                "릴리스노트.txt",
                "예산관리표.xlsx",
                "사용자설명서.pdf",
            ],
        ),
    ];
    for (codec, expected, names) in cases {
        let guess = detect(names, codec)
            .unwrap_or_else(|| panic!("{} corpus must be detected", expected.name()));
        assert_eq!(guess.name, *expected);
        assert!(
            guess.confidence >= AUTO_CONFIDENCE_THRESHOLD,
            "{} confidence {}",
            expected.name(),
            guess.confidence
        );
        assert!(guess.confidence <= 100);
        assert!(
            guess.alternatives.is_empty(),
            "chardetng 1.0 exposes no ranked alternatives"
        );
    }
}

#[test]
fn gb18030_four_byte_sequences_are_labelled_gb18030() {
    assert!(has_gb18030_four_byte(b"\x95\x32\x82\x36"));
    assert!(has_gb18030_four_byte(b"x\x81\x30\x81\x30y"));
    assert!(!has_gb18030_four_byte(b"\xD6\xD0"));
    assert!(!has_gb18030_four_byte(b"readme.txt"));
    assert!(!has_gb18030_four_byte(b"\x81\x30\x81"));
    assert!(!has_gb18030_four_byte(b"\x80\x30\x81\x30"));
    assert!(!has_gb18030_four_byte(b"\x81\x2F\x81\x30"));

    let names = [
        "\u{20000}研究资料.txt",
        "\u{20001}测试记录.txt",
        "民族文字\u{20BB7}.json",
        "古籍目录\u{2A6A5}.csv",
        "报告\u{1F600}最终版.docx",
        "生僻字\u{20000}\u{20001}表.xlsx",
        "说明文档.txt",
        "数据清单.csv",
    ];
    let guess = detect(&names, encoding_rs::GB18030).expect("GB18030 names must be detected");
    assert_eq!(guess.name, NameEncoding::Gb18030);
    assert!(guess.confidence >= AUTO_CONFIDENCE_THRESHOLD);

    // The same name list encoded as plain GBK carries no four-byte sequence and
    // must stay labelled GBK.
    let gbk_names = [
        "项目报告-2026年第一季度.docx",
        "会议纪要_0315.txt",
        "设计文档/接口说明.md",
    ];
    let guess = detect(&gbk_names, encoding_rs::GBK).unwrap();
    assert_eq!(guess.name, NameEncoding::Gbk);
}

#[test]
fn strict_and_lossy_decode_contract() {
    let samples: &[(&'static encoding_rs::Encoding, NameEncoding, &str)] = &[
        (encoding_rs::GBK, NameEncoding::Gbk, "项目报告-2026年.txt"),
        (
            encoding_rs::GB18030,
            NameEncoding::Gb18030,
            "\u{20000}研究资料.txt",
        ),
        (encoding_rs::BIG5, NameEncoding::Big5, "專案報告.docx"),
        (
            encoding_rs::SHIFT_JIS,
            NameEncoding::ShiftJis,
            "日本語の資料.txt",
        ),
        (
            encoding_rs::EUC_KR,
            NameEncoding::EucKr,
            "프로젝트 보고서.docx",
        ),
    ];
    for (codec, label, text) in samples {
        let raw = encode(codec, text);
        assert_eq!(
            decode_strict(&raw, *label).as_deref(),
            Some(*text),
            "{} strict",
            label.name()
        );
        assert_eq!(
            decode_lossy(&raw, *label),
            Some(((*text).to_string(), false)),
            "{} lossy",
            label.name()
        );
        assert!(encoding_for(*label).is_some());
    }

    // Invalid UTF-8: strict returns None, lossy surfaces U+FFFD instead of
    // silently dropping or rewriting the bytes.
    let bad = b"\xD6\xD0.txt";
    assert_eq!(decode_strict(bad, NameEncoding::Utf8), None);
    let (text, replaced) = decode_lossy(bad, NameEncoding::Utf8).unwrap();
    assert!(replaced, "invalid UTF-8 must be reported as lossy");
    assert_eq!(text.matches('\u{FFFD}').count(), 2);
    assert!(text.ends_with(".txt"));

    // CP437 maps every byte and is its own strict decoder; it has no
    // encoding_rs decoder.
    assert_eq!(encoding_for(NameEncoding::Cp437), None);
    assert_eq!(
        decode_strict(b"\x82", NameEncoding::Cp437).as_deref(),
        Some("é")
    );
    assert_eq!(
        decode_lossy(b"\x82", NameEncoding::Cp437),
        Some(("é".to_string(), false))
    );
    assert_eq!(decode_cp437(b"ABC"), "ABC");
    assert_eq!(decode_cp437(b"\xB0\xB1\xB2"), "░▒▓");
    assert_ne!(decode_cp437(b"\xD6\xD0"), "中");

    // Raw / unknown labels have no decoder and never panic.
    assert_eq!(decode_strict(b"abc", NameEncoding::Raw), None);
    assert_eq!(decode_lossy(b"abc", NameEncoding::Raw), None);
    assert_eq!(encoding_for(NameEncoding::Raw), None);
    assert_eq!(encoding_for(NameEncoding::Other("cp437-ish")), None);
    assert_eq!(
        decode_strict(b"abc", NameEncoding::Other("cp437-ish")),
        None
    );
    // Windows code pages outside the ZIP/TAR candidates are usable for manual
    // overrides through encoding_rs.
    assert!(encoding_for(NameEncoding::Other("windows-1252")).is_some());
    assert!(encoding_for(NameEncoding::Other("cp866")).is_some());
    assert_eq!(
        decode_strict(b"caf\xE9", NameEncoding::Other("windows-1252")).as_deref(),
        Some("café")
    );
    assert_eq!(encoding_for(NameEncoding::Utf8), Some(encoding_rs::UTF_8));
}

#[test]
fn encoding_summary_precedence_and_labels() {
    assert_eq!(NameEncodingSource::FlagUtf8.label(), "flag");
    assert_eq!(NameEncodingSource::ValidUtf8.label(), "utf8");
    assert_eq!(
        NameEncodingSource::Auto { confidence: 80 }.label(),
        "automatic"
    );
    assert_eq!(NameEncodingSource::Manual.label(), "manual");
    assert_eq!(NameEncodingSource::FallbackCp437.label(), "fallback");
    assert_eq!(
        NameEncodingSource::Auto { confidence: 80 }.confidence(),
        Some(80)
    );
    assert_eq!(NameEncodingSource::Manual.confidence(), None);
    assert_eq!(NameEncodingSource::FlagUtf8.confidence(), None);

    assert!(EncodingSummary::from_paths(std::iter::empty()).is_none());

    let flag = EncodingSummary::new(NameEncoding::Utf8, NameEncodingSource::FlagUtf8);
    let valid = EncodingSummary::new(NameEncoding::Utf8, NameEncodingSource::ValidUtf8);
    let fallback = EncodingSummary::new(NameEncoding::Cp437, NameEncodingSource::FallbackCp437);
    let auto = EncodingSummary::new(
        NameEncoding::Gbk,
        NameEncodingSource::Auto { confidence: 80 },
    );
    let manual = EncodingSummary::new(NameEncoding::Big5, NameEncodingSource::Manual);
    assert_eq!(
        flag.merge(valid),
        flag,
        "ties keep self, flag beats plain valid UTF-8"
    );
    assert_eq!(flag.merge(fallback), fallback);
    assert_eq!(fallback.merge(auto), auto);
    assert_eq!(auto.merge(manual), manual);
    assert_eq!(manual.merge(auto), manual);
    assert_eq!(auto.confidence(), Some(80));
    assert_eq!(manual.confidence(), None);

    let paths = [
        ArchPath::from_utf8("报告说明.txt"),
        ArchPath::from_raw(
            b"\xBB\xE1\xD2\xE9\xBC\xCD\xD2\xAA.txt".to_vec(),
            "会议纪要.txt".to_string(),
            NameEncoding::Gbk,
            NameEncodingSource::Auto { confidence: 90 },
        ),
    ];
    let summary = EncodingSummary::from_paths(paths.iter()).unwrap();
    assert_eq!(
        summary.encoding,
        NameEncoding::Gbk,
        "the detected legacy entry is more informative than flagged UTF-8"
    );
    assert_eq!(summary.source, NameEncodingSource::Auto { confidence: 90 });
    assert_eq!(summary.confidence(), Some(90));

    let only_flag = EncodingSummary::from_paths(paths[..1].iter()).unwrap();
    assert_eq!(only_flag.encoding, NameEncoding::Utf8);
    assert_eq!(only_flag.source, NameEncodingSource::FlagUtf8);
}
