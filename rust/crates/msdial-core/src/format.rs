//! Numbers written exactly as the C# console writes them.
//!
//! Every text export of MS-DIAL formats doubles with `double.ToString(CultureInfo.InvariantCulture)`.
//! Since .NET Core 3.0 that is the shortest string that reads back as the same double (as Rust's
//! `{}`), but it switches to exponent notation when the decimal exponent is 17 or more or below
//! -4, and writes the exponent with a sign and at least two digits: `1E+17`, `1E-05`,
//! `1.2345678901234568E+20`. The cases in the tests were printed by .NET 8.

/// `x.ToString(CultureInfo.InvariantCulture)` for a `double`.
pub fn dotnet_f64(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }

    // The digits: as many as the shortest round-trip form needs, rounded from the exact binary
    // value with ties to even. Rust's shortest form ("{:e}") has the right length but breaks an
    // exact tie upwards: 1611.45635986328125 (exactly representable) prints as ...2813 in Rust and
    // ...2812 in .NET. Values read from 32-bit arrays hit this about once in fifty, so the digits
    // come from the exact-precision formatter, which rounds ties to even, as .NET does -- unless
    // that candidate does not read back as x. Just above a power of two the gap below is half the
    // gap above, so the even candidate can fall outside x's rounding interval: -2^-24 is
    // ...539062|5E-08 exactly, and only ...539063 reads back. There the shortest form is the one.
    // Checked against .NET 8 on 300,000 values spread over the whole double range.
    let shortest = format!("{x:e}");
    let significant = shortest.split_once('e').map_or(0, |(m, _)| m.bytes().filter(u8::is_ascii_digit).count());
    let even = format!("{:.*e}", significant.saturating_sub(1), x);
    let sci = if even.parse::<f64>() == Ok(x) { even } else { shortest };
    let (mantissa, exponent) = sci.split_once('e').expect("LowerExp always has an exponent");
    let exponent: i32 = exponent.parse().expect("LowerExp exponent is an integer");
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();

    let mut out = String::with_capacity(digits.len() + 8);
    if negative {
        out.push('-');
    }
    if !(-4..17).contains(&exponent) {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('E');
        out.push(if exponent < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exponent.abs()));
    } else if exponent < 0 {
        out.push_str("0.");
        for _ in 0..(-exponent - 1) {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        let int_len = exponent as usize + 1;
        if digits.len() <= int_len {
            out.push_str(&digits);
            for _ in digits.len()..int_len {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..int_len]);
            out.push('.');
            out.push_str(&digits[int_len..]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::dotnet_f64;

    /// Each expected string is what .NET 8 printed for the value (`x.ToString(InvariantCulture)`).
    #[test]
    // The tie cases are written with every digit of their exact binary value on purpose.
    #[allow(clippy::excessive_precision)]
    fn matches_dotnet() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (-2.5, "-2.5"),
            (0.013, "0.013"),
            (195.0877, "195.0877"),
            (3.3063925748550735, "3.3063925748550735"),
            (0.0001, "0.0001"),
            (0.00001, "1E-05"),
            (-0.00001, "-1E-05"),
            (0.000015, "1.5E-05"),
            (0.000099, "9.9E-05"),
            (0.00012345, "0.00012345"),
            (1.5e-7, "1.5E-07"),
            (123456789012345.6, "123456789012345.6"),
            (100000000000000.0, "100000000000000"),
            (99999999999999.98, "99999999999999.98"),
            (1e15, "1000000000000000"),
            (1234567890123456.7, "1234567890123456.8"),
            (1e16, "10000000000000000"),
            (9.999e16, "99990000000000000"),
            (12345678901234567.0, "12345678901234568"),
            (1e17, "1E+17"),
            (-1e17, "-1E+17"),
            (1.2e17, "1.2E+17"),
            (123456789012345678.0, "1.2345678901234568E+17"),
            (12345678901234567890.0, "1.2345678901234567E+19"),
            // Exact ties: to even, unless the even candidate does not read back.
            (1611.45635986328125, "1611.4563598632812"),
            (694.84478759765625, "694.8447875976562"),
            (-5.9604644775390625e-8, "-5.960464477539063E-08"),
            (1e100, "1E+100"),
            (f64::MAX, "1.7976931348623157E+308"),
            (5e-324, "5E-324"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for &(x, expected) in cases {
            assert_eq!(dotnet_f64(x), expected, "{x:e}");
        }
    }
}
