// Escala larga española, igual que num2words: un billón equivale a un millón de millones.
pub fn cardinal(n: u128) -> String {
    const SMALL: [&str; 30] = [
        "cero",
        "uno",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "seis",
        "siete",
        "ocho",
        "nueve",
        "diez",
        "once",
        "doce",
        "trece",
        "catorce",
        "quince",
        "dieciséis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
        "veintiuno",
        "veintidós",
        "veintitrés",
        "veinticuatro",
        "veinticinco",
        "veintiséis",
        "veintisiete",
        "veintiocho",
        "veintinueve",
    ];
    if n < 30 {
        return SMALL[n as usize].into();
    }
    if n < 100 {
        let tens = [
            "",
            "",
            "",
            "treinta",
            "cuarenta",
            "cincuenta",
            "sesenta",
            "setenta",
            "ochenta",
            "noventa",
        ][n as usize / 10];
        return if n.is_multiple_of(10) {
            tens.into()
        } else {
            format!("{tens} y {}", cardinal(n % 10))
        };
    }
    if n == 100 {
        return "cien".into();
    }
    if n < 1000 {
        let h = [
            "",
            "ciento",
            "doscientos",
            "trescientos",
            "cuatrocientos",
            "quinientos",
            "seiscientos",
            "setecientos",
            "ochocientos",
            "novecientos",
        ][n as usize / 100];
        return join(h.into(), n % 100);
    }
    for (scale, singular, plural) in [
        (1_000_000_000_000_000_000, "un trillón", "trillones"),
        (1_000_000_000_000, "un billón", "billones"),
        (1_000_000, "un millón", "millones"),
        (1000, "mil", "mil"),
    ] {
        if n >= scale {
            let q = n / scale;
            let prefix = if q == 1 {
                singular.into()
            } else {
                format!("{} {plural}", apocope(&cardinal(q)))
            };
            return join(prefix, n % scale);
        }
    }
    n.to_string()
}
fn join(prefix: String, rest: u128) -> String {
    if rest == 0 {
        prefix
    } else {
        format!("{prefix} {}", cardinal(rest))
    }
}
fn apocope(s: &str) -> String {
    if let Some(p) = s.strip_suffix("veintiuno") {
        format!("{p}veintiún")
    } else if let Some(p) = s.strip_suffix("uno") {
        format!("{p}un")
    } else {
        s.into()
    }
}
pub fn number(raw: &str) -> String {
    let clean = raw.replace('.', "");
    let (integer, decimals) = clean
        .split_once(',')
        .map_or((clean.as_str(), None), |(a, b)| (a, Some(b)));
    let negative = integer.starts_with('-');
    let Some(n) = integer
        .trim_start_matches('-')
        .parse::<u128>()
        .ok()
        .or_else(|| integer.is_empty().then_some(0))
    else {
        return raw.into();
    };
    let mut out = format!("{}{}", if negative { "menos " } else { "" }, cardinal(n));
    if let Some(d) = decimals {
        let zeros = d.chars().take_while(|c| *c == '0').count();
        let mut words = vec!["cero".to_owned(); zeros];
        if let Ok(rest) = d.get(zeros..).unwrap_or_default().parse::<u128>() {
            words.push(cardinal(rest));
        } else if zeros != d.len() {
            return raw.into();
        }
        out.push_str(" coma ");
        out.push_str(&words.join(" "));
    }
    out
}
pub fn ordinal(n: u128) -> String {
    const ONES: [&str; 10] = [
        "", "primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo",
        "noveno",
    ];
    if n == 0 {
        return String::new();
    }
    if (11..13).contains(&n) {
        return format!("décimo{}", ONES[(n - 10) as usize]);
    }
    for (scale, word) in [
        (1_000_000_000_000_000_000, "quintillonésimo"),
        (1_000_000_000_000_000, "cuatrillonésimo"),
        (1_000_000_000_000, "trillonésimo"),
        (1_000_000_000, "billonésimo"),
        (1_000_000, "millonésimo"),
        (1000, "milésimo"),
    ] {
        if n >= scale {
            let q = n / scale;
            let mut out = if q == 1 {
                word.to_owned()
            } else {
                format!("{}{word}", cardinal(q))
            };
            if !n.is_multiple_of(scale) {
                out.push(' ');
                out.push_str(&ordinal(n % scale));
            }
            return out;
        }
    }
    let mut rest = n;
    let mut parts = Vec::new();
    for (value, word) in [
        (900, "noningentésimo"),
        (800, "octingentésimo"),
        (700, "septingentésimo"),
        (600, "sexcentésimo"),
        (500, "quingentésimo"),
        (400, "cuadringentésimo"),
        (300, "tricentésimo"),
        (200, "ducentésimo"),
        (100, "centésimo"),
        (90, "nonagésimo"),
        (80, "octogésimo"),
        (70, "septuagésimo"),
        (60, "sexagésimo"),
        (50, "quincuagésimo"),
        (40, "cuadragésimo"),
        (30, "trigésimo"),
        (20, "vigésimo"),
        (10, "décimo"),
    ] {
        if rest >= value {
            if rest / value > 1 {
                return cardinal(n);
            }
            parts.push(word);
            rest %= value;
        }
    }
    if rest > 0 {
        parts.push(ONES[rest as usize]);
    }
    parts.join(" ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeros() {
        for (n, s) in [
            (0, "cero"),
            (1, "uno"),
            (15, "quince"),
            (21, "veintiuno"),
            (100, "cien"),
            (101, "ciento uno"),
            (1000, "mil"),
            (1_000_000, "un millón"),
            (2_500_000, "dos millones quinientos mil"),
        ] {
            assert_eq!(cardinal(n), s);
        }
        assert_eq!(number("9,05"), "nueve coma cero cinco");
        assert_eq!(number("23,5"), "veintitrés coma cinco");
        assert_eq!(ordinal(21), "vigésimo primero");
        assert_eq!(ordinal(3), "tercero");
    }
}
