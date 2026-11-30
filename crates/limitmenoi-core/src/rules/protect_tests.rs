use regex::Regex;

use super::*;

/// Asserts that each of `kept` is protected and each of `not` is not, when
/// they appear together in one text.
fn check(kept: &[&str], not: &[&str]) {
    let text = kept
        .iter()
        .chain(not)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let protected = protect(&text, &[]);
    for line in kept {
        assert!(
            protected.lines().iter().any(|l| l == line),
            "expected protected: {line:?}\nprotected: {:?}",
            protected.lines()
        );
    }
    for line in not {
        assert!(
            !protected.lines().iter().any(|l| l == line),
            "expected not protected: {line:?}"
        );
    }
}

#[test]
fn rustc_errors_and_locations() {
    check(
        &[
            "error[E0308]: mismatched types",
            "  --> src/main.rs:4:18",
            "warning: unused variable: `x`",
        ],
        &["   Compiling foo v0.1.0"],
    );
}

#[test]
fn python_traceback() {
    check(
        &[
            "Traceback (most recent call last):",
            "  File \"app.py\", line 3, in <module>",
            "ZeroDivisionError: division by zero",
        ],
        &["Collecting requests"],
    );
}

#[test]
fn node_and_typescript() {
    check(
        &[
            "src/index.ts(3,7): error TS2322: Type 'string' is not assignable to type 'number'.",
            "    at Object.<anonymous> (/app/index.js:3:9)",
        ],
        &["added 120 packages in 3s"],
    );
}

#[test]
fn go_build_and_test() {
    check(
        &[
            "./main.go:5:2: undefined: foo",
            "--- FAIL: TestAdd (0.00s)",
            "    main_test.go:9: got 3, want 4",
        ],
        &["ok  \texample.com/m\t0.002s"],
    );
}

#[test]
fn cargo_test_failures() {
    check(
        &[
            "test tests::adds ... FAILED",
            "thread 'tests::adds' panicked at src/lib.rs:10:9:",
            "assertion `left == right` failed",
            "  left: 3",
            " right: 4",
            "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
        ],
        &["test tests::other ... ok"],
    );
}

#[test]
fn pytest_and_jest() {
    check(
        &[
            "FAILED tests/test_x.py::test_add - assert 3 == 4",
            "E       assert 3 == 4",
            "  ● adds › works",
            "    Expected: 4",
            "    Received: 3",
        ],
        &["tests/test_x.py::test_ok PASSED"],
    );
}

#[test]
fn zero_error_summaries_are_not_protected() {
    check(&[], &["0 errors", "Found 0 errors."]);
}

#[test]
fn user_patterns_are_matched_line_by_line() {
    let pattern = [Regex::new(r"(?s)ACME-\d+.*end").unwrap()];

    assert_eq!(
        protect("code ACME-42 end", &pattern).lines(),
        ["code ACME-42 end"]
    );
    assert!(protect("ACME-42\nend", &pattern).is_empty());
}

#[test]
fn duplicates_are_listed_once_in_first_occurrence_order() {
    let pattern = [Regex::new(r"^E\d").unwrap()];

    assert_eq!(protect("E1\nok\nE2\nE1", &pattern).lines(), ["E1", "E2"]);
}

#[test]
fn preserved_in_checks_order_and_whole_lines() {
    let protected = protect("E1\nE2", &[Regex::new(r"^E\d").unwrap()]);

    assert!(protected.preserved_in("x\nE1\ny\nE2"));
    assert!(!protected.preserved_in("E2\nE1"));
    assert!(!protected.preserved_in("E1 [repeated 2 times]\nE2"));
    assert!(protected.preserved_in("E1\n[repeated 2 times]\nE2"));
}

#[test]
fn crlf_line_endings_do_not_count_as_a_change() {
    let protected = protect("E1\r\nok\r\n", &[Regex::new(r"^E\d").unwrap()]);

    assert_eq!(protected.lines(), ["E1"]);
    assert!(protected.preserved_in("E1\nok\n"));
}

#[test]
fn nothing_protected_is_always_preserved() {
    let protected = protect("just output", &[]);

    assert!(protected.is_empty());
    assert!(protected.preserved_in(""));
}

#[test]
fn debug_output_never_shows_protected_text() {
    let protected = protect("error: secret detail", &[]);

    let debug = format!("{protected:?}");

    assert!(!debug.contains("secret detail"), "{debug}");
    assert!(debug.contains('1'), "{debug}");
}

#[test]
fn ansi_coloured_errors_are_protected_verbatim() {
    let coloured = "\x1b[1m\x1b[31merror\x1b[0m: boom";
    let rustc = "\x1b[0m\x1b[1m\x1b[38;5;9merror[E0308]\x1b[0m: x";

    let protected = protect(&format!("{coloured}\n{rustc}\nplain"), &[]);

    assert_eq!(protected.lines(), [coloured, rustc]);
}

#[test]
fn package_manager_and_tool_failures() {
    check(
        &[
            "npm ERR! code ELIFECYCLE",
            "FAIL\texample.com/m\t0.1s",
            "=== 1 failed, 2 passed in 0.12s ===",
            "Tests:       1 failed, 1 total",
            "Found 2 errors in 1 file.",
            "Exception in thread \"main\" java.lang.NullPointerException",
            "Command failed with exit code 1.",
            "exit status 1",
            "error: build failed",
            "Segmentation fault (core dumped)",
        ],
        &[
            "=== 3 passed in 0.12s ===",
            "Tests:       2 passed, 2 total",
        ],
    );
}

#[test]
fn zero_failure_counts_are_not_protected() {
    check(
        &[],
        &["0 failed", "Found 0 errors in 0 files.", "exit status 0"],
    );
}

#[test]
fn interleaved_repeats_need_one_copy_in_order() {
    let protected = protect("A\nB\nA", &[Regex::new(r"^[AB]$").unwrap()]);

    assert_eq!(protected.lines(), ["A", "B"]);
    assert!(protected.preserved_in("A\nB"));
    assert!(protected.preserved_in("A\nB\nA"));
    assert!(!protected.preserved_in("B\nA"));
}
