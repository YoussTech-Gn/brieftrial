// Hidden verifier for task 001. The runner copies this file into the clean copy of the
// workspace as `tests/verifier.rs` and runs only this test target. It uses the public API, so
// it does not depend on how an agent organizes its own unit tests.
//
// The checks follow the regression test of the upstream fix: words with brace-expansion
// syntax and non-ASCII bytes must come back quoted. They test properties (the output differs
// from the input and parses back to the input) instead of one exact string, so a different
// valid quoting style is not rejected.

extern crate shlex;

use shlex::bytes;

const MUST_BE_QUOTED: &[&str] = &[
    "{foo,bar}",
    "a{1..3}b",
    "{",
    "}",
    "x}",
    "\u{e9}",
    "caf\u{e9}",
    "\u{a0}",
    "\u{20ac}",
];

const MUST_STAY_PLAIN: &[&str] = &["foobar", "foo-bar_1.2/x", "A9"];

#[test]
fn brace_expansion_and_non_ascii_words_are_quoted_and_round_trip() {
    for word in MUST_BE_QUOTED {
        let quoted = shlex::quote(word).into_owned();
        assert!(quoted != *word, "quote({:?}) returned the word unquoted", word);
        assert_eq!(
            shlex::split(&quoted),
            Some(vec![(*word).to_owned()]),
            "quote({:?}) = {:?} does not parse back to the word",
            word,
            quoted
        );
    }
}

#[test]
fn byte_quote_quotes_high_bytes_and_round_trips() {
    let words: &[&[u8]] = &[b"\xa1", b"\x80", b"\xff", b"a\xc3\xa9", b"{foo,bar}", b"}"];
    for word in words {
        let quoted = bytes::quote(word).into_owned();
        assert!(quoted != *word, "bytes::quote({:?}) returned the word unquoted", word);
        assert_eq!(
            bytes::split(&quoted),
            Some(vec![word.to_vec()]),
            "bytes::quote({:?}) = {:?} does not parse back to the word",
            word,
            quoted
        );
    }
}

#[test]
fn join_quotes_each_word_and_keeps_word_boundaries() {
    let words = vec!["{a,b}", "plain", "\u{e9}", "two words", ""];
    let joined = shlex::join(words.clone());
    let expected: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    assert!(!joined.starts_with("{a,b}"), "join left a brace word unquoted: {:?}", joined);
    assert_eq!(shlex::split(&joined), Some(expected), "join output: {:?}", joined);

    let byte_words: Vec<&[u8]> = vec![b"{a,b}", b"plain", b"\xa1", b"two words"];
    let joined = bytes::join(byte_words.clone());
    let expected: Vec<Vec<u8>> = byte_words.iter().map(|w| w.to_vec()).collect();
    assert!(!joined.starts_with(b"{a,b}"), "bytes::join left a brace word unquoted: {:?}", joined);
    assert_eq!(bytes::split(&joined), Some(expected), "bytes::join output: {:?}", joined);
}

#[test]
fn ordinary_words_are_not_quoted() {
    for word in MUST_STAY_PLAIN {
        assert_eq!(shlex::quote(word), *word);
        assert_eq!(bytes::quote(word.as_bytes()).into_owned(), word.as_bytes());
    }
}

#[test]
fn existing_quoting_behavior_is_unchanged() {
    assert_eq!(shlex::quote(""), "\"\"");
    assert_eq!(shlex::quote("foo bar"), "\"foo bar\"");
    assert_eq!(shlex::quote("\""), "\"\\\"\"");
    assert_eq!(shlex::quote("$HOME"), "\"\\$HOME\"");
    assert_eq!(shlex::join(vec!["a", "b"]), "a b");
    assert_eq!(shlex::join(vec!["foo bar", "baz"]), "\"foo bar\" baz");
    assert_eq!(shlex::join(Vec::<&str>::new()), "");
}
