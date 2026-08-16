use miniserde::json;
use miniserde::ser::{Fragment, RawNumber, Serialize};

struct ExactNumber(&'static str);

impl Serialize for ExactNumber {
    fn begin(&self) -> Fragment<'_> {
        Fragment::Number(RawNumber::new(self.0).unwrap())
    }
}

#[test]
fn test_ser() {
    let cases = &[
        (1.0, "1.0"),
        (f64::NAN.copysign(1.0), "null"),
        (f64::NAN.copysign(-1.0), "null"),
        (f64::INFINITY, "null"),
        (f64::NEG_INFINITY, "null"),
    ];

    for (number, expected) in cases {
        let actual = json::to_string(number);
        assert_eq!(actual, *expected);
    }
}

#[test]
fn test_ser_exact_number_lexeme() {
    let number = ExactNumber("0.123456789012345678901234567890");
    assert_eq!(json::to_string(&number), "0.123456789012345678901234567890");
}

#[test]
fn test_raw_number_validation() {
    for value in ["0", "-0", "12.50", "1e-9", "-2.5E+10"] {
        let number = RawNumber::new(value).unwrap();
        assert_eq!(number.as_str(), value);
        assert_eq!(json::to_string(&number), value);
    }

    for value in ["", "-", ".1", "01", "1.", "1e", "1e+", "NaN"] {
        assert!(
            RawNumber::new(value).is_none(),
            "accepted invalid number {value:?}"
        );
    }
}
