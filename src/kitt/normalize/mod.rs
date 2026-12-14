mod numbers;
use numbers::{number, ordinal};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Normalizer {
    #[default]
    Plane,
    Ptts,
    Ninguno,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglas {
    pub markdown: bool,
    pub emojis: bool,
    pub correos: bool,
    pub urls: bool,
    pub abreviaturas: bool,
    pub horas: bool,
    pub fechas: bool,
    pub monedas: bool,
    pub unidades: bool,
    pub ordinales: bool,
    pub siglas: bool,
    pub numeros: bool,
    pub atajos: bool,
}
impl Default for Reglas {
    fn default() -> Self {
        Self {
            markdown: true,
            emojis: true,
            correos: true,
            urls: true,
            abreviaturas: true,
            horas: true,
            fechas: true,
            monedas: true,
            unidades: true,
            ordinales: true,
            siglas: true,
            numeros: true,
            atajos: true,
        }
    }
}
impl Reglas {
    pub fn enabled(&self, key: &str) -> bool {
        match key {
            "markdown" => self.markdown,
            "emojis" => self.emojis,
            "correos" => self.correos,
            "urls" => self.urls,
            "abreviaturas" => self.abreviaturas,
            "horas" => self.horas,
            "fechas" => self.fechas,
            "monedas" => self.monedas,
            "unidades" => self.unidades,
            "ordinales" => self.ordinales,
            "siglas" => self.siglas,
            "numeros" => self.numeros,
            "atajos" => self.atajos,
            _ => true,
        }
    }
    pub fn toggle(&mut self, key: &str) {
        match key {
            "markdown" => self.markdown = !self.markdown,
            "emojis" => self.emojis = !self.emojis,
            "correos" => self.correos = !self.correos,
            "urls" => self.urls = !self.urls,
            "abreviaturas" => self.abreviaturas = !self.abreviaturas,
            "horas" => self.horas = !self.horas,
            "fechas" => self.fechas = !self.fechas,
            "monedas" => self.monedas = !self.monedas,
            "unidades" => self.unidades = !self.unidades,
            "ordinales" => self.ordinales = !self.ordinales,
            "siglas" => self.siglas = !self.siglas,
            "numeros" => self.numeros = !self.numeros,
            "atajos" => self.atajos = !self.atajos,
            _ => {}
        }
    }
}
const LETRAS: &[(&str, &str)] = &[
    ("A", "a"),
    ("B", "be"),
    ("C", "ce"),
    ("D", "de"),
    ("E", "e"),
    ("F", "efe"),
    ("G", "ge"),
    ("H", "hache"),
    ("I", "i"),
    ("J", "jota"),
    ("K", "ka"),
    ("L", "ele"),
    ("M", "eme"),
    ("N", "ene"),
    ("Ñ", "eñe"),
    ("O", "o"),
    ("P", "pe"),
    ("Q", "cu"),
    ("R", "erre"),
    ("S", "ese"),
    ("T", "te"),
    ("U", "u"),
    ("V", "uve"),
    ("W", "uve doble"),
    ("X", "equis"),
    ("Y", "ye"),
    ("Z", "zeta"),
];
const SE_LEEN: &[&str] = &[
    "DIAN", "FIFA", "ICFES", "IVA", "NASA", "ONU", "OTAN", "OVNI", "PYME", "SIDA", "UNICEF",
];
const ABREV: &[(&str, &str)] = &[
    ("Dr.", "doctor"),
    ("Dra.", "doctora"),
    ("Sr.", "señor"),
    ("Sra.", "señora"),
    ("Srta.", "señorita"),
    ("Ud.", "usted"),
    ("Uds.", "ustedes"),
    ("etc.", "etcétera"),
    ("aprox.", "aproximadamente"),
    ("núm.", "número"),
    ("pág.", "página"),
    ("Av.", "avenida"),
    ("Cra.", "carrera"),
];
const UNIDADES: &[(&str, &str)] = &[
    ("kg", "kilos"),
    ("g", "gramos"),
    ("mg", "miligramos"),
    ("km", "kilómetros"),
    ("m", "metros"),
    ("cm", "centímetros"),
    ("mm", "milímetros"),
    ("l", "litros"),
    ("ml", "mililitros"),
    ("km/h", "kilómetros por hora"),
    ("h", "horas"),
    ("min", "minutos"),
    ("s", "segundos"),
    ("GB", "gigas"),
    ("MB", "megas"),
    ("TB", "teras"),
];
const MESES: &[&str] = &[
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const FRACCIONES: &[(&str, &str)] = &[
    ("½", "un medio"),
    ("⅓", "un tercio"),
    ("⅔", "dos tercios"),
    ("¼", "un cuarto"),
    ("¾", "tres cuartos"),
    ("⅛", "un octavo"),
];
const SIMBOLOS: &[(&str, &str)] = &[
    ("±", " más o menos "),
    ("×", " por "),
    ("÷", " entre "),
    ("≈", " aproximadamente "),
    ("≠", " distinto de "),
    ("≤", " menor o igual que "),
    ("≥", " mayor o igual que "),
    ("<", " menor que "),
    (">", " mayor que "),
    ("‰", " por mil"),
    ("§", " sección "),
    ("∞", " infinito "),
    ("√", " raíz de "),
    ("π", " pi "),
    ("µ", " micro"),
    ("Ω", " ohmios"),
    ("→", ", "),
    ("←", ", "),
    ("⇒", ", "),
    ("•", ", "),
    ("·", ", "),
    ("|", ", "),
    ("~", " unos "),
    ("€", " euros "),
    ("£", " libras "),
    ("¥", " yenes "),
    ("°", " grados "),
];
const DOMINIOS: &[(&str, &str)] = &[
    ("com", "com"),
    ("co", "ce o"),
    ("es", "es"),
    ("org", "org"),
    ("net", "net"),
    ("io", "i o"),
    ("ai", "a i"),
    ("mx", "eme equis"),
    ("gov", "gov"),
    ("edu", "edu"),
    ("app", "app"),
    ("dev", "dev"),
];
fn lookup<'a>(table: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    table.iter().find_map(|(k, v)| (*k == key).then_some(*v))
}
fn spell(s: &str) -> String {
    s.chars()
        .map(|c| {
            lookup(LETRAS, &c.to_uppercase().to_string())
                .map(str::to_owned)
                .unwrap_or_else(|| c.to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// Si una palabra en mayúsculas se puede leer como palabra española (vocales y grupos de consonantes posibles).
fn pronounceable(word: &str) -> bool {
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    let vowel = |c: &char| "aeiouáéíóúü".contains(*c);
    if lower.len() < 2 || !lower.iter().any(vowel) {
        return false;
    }
    let consonants: Vec<String> = lower
        .split(vowel)
        .map(|run| run.iter().collect::<String>())
        .collect();
    let onset = |s: &str| {
        s.len() <= 1
            || matches!(
                s,
                "bl" | "br"
                    | "cl"
                    | "cr"
                    | "dr"
                    | "fl"
                    | "fr"
                    | "gl"
                    | "gr"
                    | "pl"
                    | "pr"
                    | "tr"
                    | "ch"
                    | "ll"
                    | "rr"
            )
    };
    let (first, last) = (&consonants[0], &consonants[consonants.len() - 1]);
    let middle_ok = consonants[1..consonants.len() - 1].iter().all(|run| {
        run.chars().count() <= 2 || onset(&run[run.len() - 2..]) && run.chars().count() == 3
    });
    onset(first) && last.chars().count() <= 1 && middle_ok
}
fn shouted(run: &str) -> String {
    let words: Vec<&str> = run.split_whitespace().collect();
    if words.len() < 3 && !words.iter().any(|w| w.chars().count() >= 5) {
        return run.into();
    }
    words
        .iter()
        .map(|w| {
            if SE_LEEN.contains(w) || !pronounceable(w) {
                (*w).to_string()
            } else {
                w.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn roman(s: &str) -> u128 {
    let values: Vec<u128> = s
        .chars()
        .map(|c| match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => 0,
        })
        .collect();
    let mut signed = 0i128;
    for (i, v) in values.iter().enumerate() {
        signed += if values.get(i + 1).is_some_and(|next| next > v) {
            -(*v as i128)
        } else {
            *v as i128
        };
    }
    signed.max(0) as u128
}
fn web(s: &str) -> String {
    let mut url = s;
    for prefix in ["https://", "http://", "ftp://"] {
        if url
            .get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
        {
            url = &url[prefix.len()..];
            break;
        }
    }
    if url.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("www.")) {
        url = &url[4..];
    }
    url = url.trim_end_matches(['/', '.', ',', ';', ':']);
    url = url.split(['?', '#']).next().unwrap_or_default();
    let (domain, path) = url.split_once('/').unwrap_or((url, ""));
    let parts: Vec<_> = domain.split('.').collect();
    let mut said = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let lower = p.to_lowercase();
            if i + 1 == parts.len() || i > 0 && lookup(DOMINIOS, &lower).is_some() {
                lookup(DOMINIOS, &lower)
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        if p.chars().count() <= 2
                            || !p
                                .chars()
                                .any(|c| "aeiouáéíóú".contains(c.to_ascii_lowercase()))
                        {
                            spell(p)
                        } else {
                            p.to_string()
                        }
                    })
            } else {
                p.replace('-', " guion ")
            }
        })
        .collect::<Vec<_>>()
        .join(" punto ");
    let paths: Vec<_> = path.split('/').filter(|p| !p.is_empty()).collect();
    if !paths.is_empty() && paths.len() <= 2 && paths.iter().all(|p| p.chars().count() <= 20) {
        for p in paths {
            said.push_str(" barra ");
            said.push_str(&p.replace(['-', '_', '.'], " "));
        }
    }
    format!(" {said} ")
}
enum Pattern {
    Fast(regex::Regex),
    Fancy(fancy_regex::Regex),
}
struct Step {
    group: &'static str,
    pattern: Option<Pattern>,
    action: fn(&[&str]) -> String,
}
impl Step {
    fn new(group: &'static str, pattern: &str, action: fn(&[&str]) -> String) -> Self {
        let compiled = match regex::Regex::new(pattern) {
            Ok(r) => Some(Pattern::Fast(r)),
            Err(_) => fancy_regex::Regex::new(pattern).ok().map(Pattern::Fancy),
        };
        Self {
            group,
            pattern: compiled,
            action,
        }
    }
    fn apply(&self, text: &str, mut action: impl FnMut(&[&str]) -> String) -> String {
        match &self.pattern {
            Some(Pattern::Fast(r)) => r
                .replace_all(text, |c: &regex::Captures<'_>| {
                    let v: Vec<_> = (0..c.len())
                        .map(|i| c.get(i).map_or("", |m| m.as_str()))
                        .collect();
                    action(&v)
                })
                .into_owned(),
            Some(Pattern::Fancy(r)) => {
                let mut out = String::with_capacity(text.len());
                let mut end = 0;
                for c in r.captures_iter(text) {
                    let Ok(c) = c else { return text.into() };
                    let Some(m) = c.get(0) else { continue };
                    out.push_str(&text[end..m.start()]);
                    let v: Vec<_> = (0..c.len())
                        .map(|i| c.get(i).map_or("", |m| m.as_str()))
                        .collect();
                    out.push_str(&action(&v));
                    end = m.end();
                }
                out.push_str(&text[end..]);
                out
            }
            None => text.into(),
        }
    }
}
const MODIFIER: &str =
    r"ctrl|control|alt|altgr|shift|mayús|mayus|super|meta|win|cmd|command|option|opt|fn|⌘|⌥|⇧|⌃";
const KEY: &str = r"ctrl|control|alt|altgr|shift|mayús|mayus|super|meta|win|cmd|command|option|opt|fn|⌘|⌥|⇧|⌃|enter|intro|return|esc|escape|tab|space|espacio|backspace|retroceso|delete|del|supr|suprimir|insert|ins|home|inicio|end|fin|pgup|pgdn|pageup|pagedown|re ?pág|av ?pág|up|down|left|right|arriba|abajo|izquierda|derecha|print|impr ?pant|f\d{1,2}|\d|[a-zñ]|[,.;\-=/`'\[\]]";
/// Cómo se dice cada tecla de un atajo.
fn key_name(key: &str) -> String {
    let lower = key.to_lowercase();
    let name = match lower.as_str() {
        "ctrl" | "control" | "⌃" => "control",
        "alt" => "alt",
        "altgr" => "alt gr",
        "shift" | "⇧" => "shift",
        "mayús" | "mayus" => "mayúsculas",
        "super" => "súper",
        "meta" => "meta",
        "win" => "windows",
        "cmd" | "command" | "⌘" => "comando",
        "option" | "opt" | "⌥" => "opción",
        "fn" => "efe ene",
        "enter" | "intro" | "return" => "enter",
        "esc" | "escape" => "escape",
        "tab" => "tab",
        "space" | "espacio" => "espacio",
        "backspace" | "retroceso" => "retroceso",
        "delete" | "del" | "supr" | "suprimir" => "suprimir",
        "insert" | "ins" => "insert",
        "home" | "inicio" => "inicio",
        "end" | "fin" => "fin",
        "pgup" | "pageup" => "re pág",
        "pgdn" | "pagedown" => "av pág",
        "up" | "arriba" => "flecha arriba",
        "down" | "abajo" => "flecha abajo",
        "left" | "izquierda" => "flecha izquierda",
        "right" | "derecha" => "flecha derecha",
        "print" => "imprimir pantalla",
        "," => "coma",
        "." => "punto",
        ";" => "punto y coma",
        "-" => "menos",
        "=" => "igual",
        "/" => "barra",
        "`" => "acento grave",
        "'" => "comilla",
        "[" => "corchete",
        "]" => "cierra corchete",
        _ => "",
    };
    if !name.is_empty() {
        return name.into();
    }
    if let Some(n) = lower
        .strip_prefix('f')
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    {
        return format!("efe {}", number(n));
    }
    if lower.chars().count() == 1 && lower.chars().all(|c| c.is_ascii_digit()) {
        return number(&lower);
    }
    if lower.chars().count() == 1 {
        return spell(&key.to_uppercase()).to_lowercase();
    }
    lower
}
const NUM: &str = r"\d{1,3}(?:\.\d{3})+(?:,\d+)?|\d+(?:,\d+)?";
static STEPS: LazyLock<Vec<Step>> = LazyLock::new(|| {
    let mut v = Vec::new();
    macro_rules! step {
        ($g:expr,$p:expr,$a:expr) => {
            v.push(Step::new($g, $p, $a));
        };
    }
    // Caracteres invisibles que dejan las apps de chat entre los puntos de una lista.
    step!("", "[\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}]", |_| {
        String::new()
    });
    // Atajos de teclado: «Ctrl+Alt+L» → «control más alt más ele». Empiezan por una tecla
    // modificadora para no confundirlos con sumas («2+2») ni con «C++».
    step!(
        "atajos",
        &format!(r"(?i)(?<![\w+])(?:{MODIFIER})(?:\s*\+\s*(?:{KEY}))+(?![\w+])"),
        |c| c[0]
            .split('+')
            .map(|k| key_name(k.trim()))
            .collect::<Vec<_>>()
            .join(" más ")
    );
    step!("markdown", r"\[([^\]]+)\]\([^)]+\)", |c| c[1].into());
    step!("markdown", r"(?m)^\s{0,3}#{1,6}\s*", |_| String::new());
    step!("emojis", r"[©®™]", |_| String::new());
    step!(
        "abreviaturas",
        r"\b[Nn](?:\.?º|°|\.?o\.)\s?(?=\d)",
        |_| "número ".into()
    );
    step!("unidades", r"°\s?[CF]\b", |_| "°".into());
    step!("fechas", r"24/7", |_| "veinticuatro siete".into());
    // Las viñetas se quitan; en las numeradas se lee el número con un punto para que haga la pausa.
    step!(
        "markdown",
        r"(?m)^\s*(?:[-*+•]|(\d{1,3})[.)])\s+",
        |c| if c[1].is_empty() {
            String::new()
        } else {
            format!("{}. ", number(c[1]))
        }
    );
    step!("markdown", r"[*_`]{1,3}([^*_`\n]+)[*_`]{1,3}", |c| c[1]
        .into());
    // Los filtros Unicode se ejecutan en el mismo punto que previo() en Python.
    step!(
        "emojis",
        r"[\p{So}]",
        |c| if lookup(SIMBOLOS, c[0]).is_some() {
            c[0].into()
        } else {
            String::new()
        }
    );
    // Las líneas en blanco cuentan como un solo salto, para no dejar «..».
    step!("", r"\n[ \t]*(?:\n[ \t]*)+", |_| "\n".into());
    // En un texto de varias líneas (listas, títulos) la última línea también cierra con punto.
    step!("", r"(?s)\A(?=.*\n)(.*?[^.,;:!?\s])\s*\z", |c| format!(
        "{}.",
        c[1]
    ));
    // Cada salto de línea sin puntuación lleva punto: títulos y puntos de lista hacen la pausa.
    step!("", r"(?<![.,;:!?])[ \t]*\n", |_| ". ".into());
    step!("", r"\s*\n\s*", |_| " ".into());
    for (key, _) in FRACCIONES {
        step!("fechas", &regex::escape(key), |c| format!(
            " {} ",
            lookup(FRACCIONES, c[0]).unwrap_or(c[0])
        ));
    }
    step!("unidades", r"([a-zñ]+)²", |c| format!(
        "{} cuadrados",
        c[1]
    ));
    step!("unidades", r"²", |_| " al cuadrado".into());
    step!("unidades", r"([a-zñ]+)³", |c| format!("{} cúbicos", c[1]));
    step!("unidades", r"³", |_| " al cubo".into());
    step!("unidades", r"\b(m|cm|km) (cuadrados|cúbicos)", |c| format!(
        "{} {}",
        lookup(UNIDADES, c[1]).unwrap_or(c[1]),
        c[2]
    ));
    step!("", r"[«»“”„]", |_| "\"".into());
    step!("", r"[‘’‚′`´]", |_| "'".into());
    step!("", r"\s*[—–―]\s*", |_| ", ".into());
    step!("", r"…", |_| "...".into());
    step!("", r"([!?¡¿])\1+", |c| c[1].into());
    step!("", r"\.{4,}", |_| "...".into());
    step!("nfkc", r"", |_| String::new());
    step!("correos", r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", |c| c[0]
        .replace('@', " arroba ")
        .replace('.', " punto ")
        .replace('_', " guion bajo "));
    step!(
        "urls",
        r"(?i)(?<![@\w.])(?:https?://|ftp://|www\.)\S+|(?<![@\w.])[\w-]+(?:\.[\w-]+)*\.(?:com|co|es|org|net|io|ai|mx|gov|edu|app|dev)(?:/\S*)?(?=[\s,;:)]|$|\.(?:\s|$))",
        |c| web(c[0])
    );
    step!("urls", r"(?<!\w)#(\w+)", |c| {
        let mut out = "numeral ".to_owned();
        let mut prev = false;
        for ch in c[1].chars() {
            if prev && ch.is_uppercase() {
                out.push(' ');
            }
            out.push(ch);
            prev = ch.is_lowercase();
        }
        out
    });
    step!("urls", r"(?<![\w.])@(\w+)", |c| format!("arroba {}", c[1]));
    step!("fechas", r"\b(\d{1,2})/(\d{1,2})/(\d{2,4})\b", |c| {
        let month = c[2]
            .parse::<usize>()
            .ok()
            .and_then(|m| m.checked_sub(1))
            .and_then(|m| MESES.get(m));
        month.map_or_else(|| c[0].into(), |m| format!("{} de {m} de {}", c[1], c[3]))
    });
    step!("fechas", r"\b(\d+)/(\d+)\b", |c| format!(
        "{} de {}",
        c[1], c[2]
    ));
    step!(
        "fechas",
        r"(?<![\d-])(\d+)\s?[-–]\s?(\d+)(?![\d-])",
        |c| format!("{} a {}", c[1], c[2])
    );
    step!("", r"\(([^()]*)\)", |c| format!(", {},", c[1]));
    step!("", r"[\[\]{}]", |_| " ".into());
    for (key, _) in SIMBOLOS {
        step!(
            match *key {
                "°" => "unidades",
                "€" => "monedas",
                _ => "emojis",
            },
            &regex::escape(key),
            |c| lookup(SIMBOLOS, c[0]).unwrap_or(c[0]).into()
        );
    }
    step!(
        "emojis",
        r#"[^\p{L}\p{N}\p{Z}.,;:¿?¡!'"\-$%&+=@/]"#,
        |_| String::new()
    );
    for (key, _) in ABREV {
        step!("abreviaturas", &format!(r"\b{}", regex::escape(key)), |c| {
            lookup(ABREV, c[0]).unwrap_or(c[0]).into()
        });
    }
    step!(
        "horas",
        r"\b(\d{1,2}):(\d{2})(?:\s*([ap]\.?\s?m\.?)(?!\w))?",
        |c| {
            let h = c[1].parse::<u128>().unwrap_or(0);
            let m = c[2].parse::<u128>().unwrap_or(0);
            let mut out = if h % 12 == 1 {
                "una".into()
            } else {
                numbers::cardinal(h)
            };
            if m != 0 {
                out.push_str(" y ");
                out.push_str(&match m {
                    15 => "cuarto".into(),
                    30 => "media".into(),
                    _ => numbers::cardinal(m),
                });
            }
            match c[3].replace([' ', '.'], "").to_lowercase().as_str() {
                "am" => out.push_str(" de la mañana"),
                "pm" => out.push_str(if h < 7 || h == 12 {
                    " de la tarde"
                } else {
                    " de la noche"
                }),
                _ => {}
            }
            out
        }
    );
    step!("numeros", r"\b\d{2,4}(?:[ -]\d{2,4}){2,}\b", |c| c[0]
        .split([' ', '-'])
        .map(|g| if g.starts_with('0') {
            g.chars()
                .map(|d| number(&d.to_string()))
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            number(g)
        })
        .collect::<Vec<_>>()
        .join(", "));
    step!("ordinales", r"\b1\.?\s?er\b", |_| "primer".into());
    step!("ordinales", r"\b3\.?\s?er\b", |_| "tercer".into());
    step!("ordinales", r"\b(\d+)\.?\s?[ºo°](?![CF])", |c| c[1]
        .parse()
        .map(ordinal)
        .unwrap_or_else(|_| c[0].into()));
    step!("ordinales", r"\b(\d+)\.?\s?ª", |c| c[1]
        .parse()
        .map(|n| {
            let o = ordinal(n);
            format!("{}a", o.strip_suffix('o').unwrap_or(&o))
        })
        .unwrap_or_else(|_| c[0].into()));
    // «$5 M», «$5 MM» o «$5 millones»: cinco millones de pesos.
    step!(
        "monedas",
        &format!(r"(US)?\$\s?({NUM})\s?(?:MM|M|millones|millón)\b"),
        |c| format!(
            "{} de {}",
            millions(c[2]),
            if c[1].is_empty() { "pesos" } else { "dólares" }
        )
    );
    step!(
        "monedas",
        &format!(r"\b(USD|US\$|COP|EUR|MXN)\s?({NUM})"),
        |c| format!("{}{}", number(c[2]), currency(c[1]))
    );
    step!(
        "monedas",
        &format!(r"({NUM})\s?(USD|COP|EUR|MXN)\b"),
        |c| format!("{}{}", number(c[1]), currency(c[2]))
    );
    // Un «$» que no acompaña a ningún número se quita («$ $5»).
    step!("monedas", r"(?<!\d)(?<!\d\s)(?:US)?\$(?!\s?\d)", |_| {
        String::new()
    });
    step!(
        "monedas",
        &format!(r"(?:US)?\$\s?({NUM})(\s+(?:dólares|pesos|USD))?"),
        |c| format!(
            "{}{}",
            number(c[1]),
            if c[2].is_empty() { " pesos" } else { c[2] }
        )
    );
    step!("monedas", &format!(r"({NUM})\s?€"), |c| format!(
        "{} euros",
        number(c[1])
    ));
    step!(
        "unidades",
        &format!(r"(-|−)?({NUM})\s?°\s?C\b"),
        |c| format!(
            "{}{} grados",
            if c[1].is_empty() { "" } else { "menos " },
            number(c[2])
        )
    );
    step!("unidades", &format!(r"({NUM})\s?%"), |c| format!(
        "{} por ciento",
        number(c[1])
    ));
    step!(
        "unidades",
        &format!(r"({NUM})\s?(km/h|kg|mg|km|cm|mm|ml|min|GB|MB|TB|g|m|l|h|s)\b"),
        |c| format!(
            "{} {}",
            number(c[1]),
            lookup(UNIDADES, c[2]).unwrap_or(c[2])
        )
    );
    step!(
        "ordinales",
        r"\b(siglo|siglos|tomo|capítulo|volumen)\s+([IVXLCDM]+)\b",
        |c| format!("{} {}", c[1], numbers::cardinal(roman(c[2])))
    );
    step!(
        "ordinales",
        r"\b([A-ZÁÉÍÓÚ][a-záéíóúñ]+)\s+([IVX]{1,4})\b",
        |c| {
            let n = roman(c[2]);
            format!(
                "{} {}",
                c[1],
                if n <= 10 {
                    ordinal(n)
                } else {
                    numbers::cardinal(n)
                }
            )
        }
    );
    // Texto gritado («LEER EN VOZ ALTA»): en una racha de palabras en mayúsculas (3 o más, o con una de 5+ letras)
    // las que se pueden pronunciar se leen como palabras; las demás (SQL, HTML) siguen siendo siglas.
    step!(
        "siglas",
        r"\b[A-ZÁÉÍÓÚÜÑ]+(?:[ \t]+[A-ZÁÉÍÓÚÜÑ]+)+\b",
        |c| shouted(c[0])
    );
    step!("siglas", r"\b([A-Z]{1,4})-?(\d+)\b", |c| format!(
        "{} {}",
        spell(c[1]),
        number(c[2])
    ));
    step!(
        "siglas",
        r"\b[A-ZÑ]{2,4}\b",
        |c| if SE_LEEN.contains(&c[0]) {
            let mut chars = c[0].chars();
            format!(
                "{}{}",
                chars.next().unwrap_or_default(),
                chars.as_str().to_lowercase()
            )
        } else {
            spell(c[0])
        }
    );
    step!("numeros", &format!(r"(?<![\w,])-({NUM})"), |c| format!(
        "menos {}",
        number(c[1])
    ));
    step!("numeros", NUM, |c| number(c[0]));
    step!("emojis", r"[&+=]", |c| match c[0] {
        "&" => " y ",
        "+" => " más ",
        _ => " igual a ",
    }
    .into());
    step!("", r"\b[A-ZÁÉÍÓÚÑ]{5,}\b", |c| if SE_LEEN.contains(&c[0]) {
        c[0].into()
    } else {
        c[0].to_lowercase()
    });
    step!("", r"[/@$]", |c| match c[0] {
        "/" => " ",
        "@" => " arroba ",
        _ => " pesos ",
    }
    .into());
    step!("", r"\s*,\s*(?:,\s*)+", |_| ", ".into());
    step!("", r"\s+([.,;:?!])", |c| c[1].into());
    step!("", r"(^|[.!?]\s*),\s*", |c| c[1].into());
    step!("", r"\s{2,}", |_| " ".into());
    v
});
fn millions(raw: &str) -> String {
    if raw == "1" {
        return "un millón".into();
    }
    let mut words = number(raw);
    if !raw.contains(',') && words.ends_with("uno") {
        words.truncate(words.len() - 3);
        words.push_str(if words.ends_with("veinti") {
            "ún"
        } else {
            "un"
        });
    }
    format!("{words} millones")
}
fn currency(s: &str) -> &str {
    match s {
        "USD" | "US$" => " dólares",
        "EUR" => " euros",
        _ => " pesos",
    }
}
// Se conserva el indicador ordinal: NFKC lo convertiría en una letra suelta.
fn compatibility(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(['º', 'ª']) {
        if let Some(last) = part.chars().last().filter(|c| matches!(c, 'º' | 'ª')) {
            out.extend(part[..part.len() - last.len_utf8()].nfkc());
            out.push(last);
        } else {
            out.extend(part.nfkc());
        }
    }
    out
}
pub fn warm_up() {
    LazyLock::force(&STEPS);
    LazyLock::force(&PROTECTIONS);
}
static PROTECTIONS: LazyLock<Vec<Step>> = LazyLock::new(|| {
    vec![
        Step::new(
            "unidades",
            &format!(r"(?:-|−)?({NUM})\s?(?:°\s?[CF]|(?:m|cm|km)[²³])"),
            |c| c[0].into(),
        ),
        Step::new("monedas", &format!(r"({NUM})\s?€"), |c| c[0].into()),
        Step::new("siglas", r"\b[A-Z]{1,4}-?\d+\b", |c| c[0].into()),
    ]
});
pub fn normalize(text: &str, rules: &Reglas) -> String {
    let mut text = text.trim().to_owned();
    let mut protected = Vec::new();
    // Las marcas solo contienen letras: ninguna regla posterior las interpreta como números o signos.
    let mut prefix = "zzreservadozz".to_owned();
    while text.contains(&prefix) {
        prefix.push('z');
    }
    for step in PROTECTIONS.iter().chain(STEPS.iter()).filter(|s| {
        !s.group.is_empty() && s.group != "nfkc" && s.group != "numeros" && !rules.enabled(s.group)
    }) {
        text = step.apply(&text, |c| {
            if step.group == "emojis"
                && lookup(SIMBOLOS, c[0]).is_some_and(|_| (step.action)(c) == c[0])
            {
                return c[0].into();
            }
            let index = protected.len();
            let mut token = prefix.clone();
            let mut n = index;
            loop {
                token.push((b'a' + (n % 26) as u8) as char);
                n /= 26;
                if n == 0 {
                    break;
                }
            }
            token.push_str("zz");
            protected.push((token.clone(), c[0].to_owned()));
            token
        });
    }
    for step in STEPS.iter() {
        if step.group == "nfkc" {
            text = compatibility(&text);
        } else if rules.enabled(step.group) {
            text = step.apply(&text, step.action);
        }
    }
    text = text.trim_matches([' ', ',']).to_owned();
    for (token, value) in protected.into_iter().rev() {
        text = text.replace(&token, &value);
    }
    text
}
pub fn configured(text: &str, settings: &crate::kitt::settings::Settings) -> String {
    match settings.normalizer {
        Normalizer::Plane => normalize(text, &settings.normalize_rules),
        Normalizer::Ptts => ptts::preprocess::normalize_text(
            text,
            ptts::preprocess::Lang::Es,
            ptts::preprocess::Rules::DEFAULT,
        ),
        Normalizer::Ninguno => text.into(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn unescape(s: &str) -> String {
        let mut chars = s.chars();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            if c == '\\' {
                out.push(match chars.next() {
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    Some(c) => c,
                    None => '\\',
                });
            } else {
                out.push(c);
            }
        }
        out
    }
    #[test]
    fn oro() {
        assert!(
            STEPS
                .iter()
                .chain(PROTECTIONS.iter())
                .all(|s| s.pattern.is_some())
        );
        let mut count = 0;
        for line in include_str!("../../../tests/normalizador_casos.tsv")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let mut columns = line.split('\t');
            let input = unescape(columns.next().unwrap_or_default());
            let expected = unescape(columns.next().unwrap_or_default());
            assert_eq!(
                normalize(&input, &Reglas::default()),
                expected,
                "Entrada: {input}"
            );
            count += 1;
        }
        assert!(count >= 60);
    }
    #[test]
    fn raros() {
        for input in [
            "",
            "😊",
            "99999999999999999999",
            "999999999999999999999999999999999999999999999999999999999999999999999",
            "15/13/2026",
            "\0\u{200d}🦊",
            "Ｎ.º ５",
            "zzreservadozz",
        ] {
            let _ = normalize(input, &Reglas::default());
        }
    }
    #[test]
    fn reglas_desactivadas() {
        for (key, input) in [
            ("markdown", "**texto**"),
            ("emojis", "😊 ×"),
            ("correos", "info@ejemplo.com"),
            ("urls", "https://ejemplo.com"),
            ("abreviaturas", "Dr."),
            ("horas", "10:30"),
            ("fechas", "3/4"),
            ("monedas", "$12.500"),
            ("unidades", "2 kg"),
            ("unidades", "-3 °C"),
            ("unidades", "2 m²"),
            ("unidades", "50 %"),
            ("monedas", "20 €"),
            ("siglas", "AV-204"),
            ("ordinales", "2.ª"),
            ("ordinales", "Felipe II"),
            ("siglas", "OMS"),
            ("numeros", "-23,5"),
        ] {
            let mut rules = Reglas::default();
            rules.toggle(key);
            assert_eq!(normalize(input, &rules), input, "Regla: {key}");
        }
    }
    #[test]
    fn texto_en_mayusculas_no_se_deletrea() {
        let r = Reglas::default();
        assert_eq!(
            normalize("LEER EN VOZ ALTA Faltan cosas que no PUEDO probar.", &r),
            "leer en voz alta Faltan cosas que no puedo probar."
        );
        assert_eq!(normalize("NO PUEDO", &r), "no puedo");
        assert!(normalize("USA SQL Y HTML HOY", &r).contains("ese cu ele"));
        // Siglas sueltas o en pareja corta siguen igual.
        assert_eq!(normalize("el PIB", &r), "el pe i be");
    }
    #[test]
    fn ajustes_anteriores() {
        let settings: crate::kitt::settings::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.normalizer, Normalizer::Plane);
        assert_eq!(settings.normalize_rules, Reglas::default());
        let rules: Reglas = serde_json::from_str(r#"{"horas":false}"#).unwrap();
        assert!(!rules.horas);
        assert!(rules.numeros);
    }
    #[test]
    #[ignore = "Medición de rendimiento; ejecutar en release"]
    fn rendimiento() {
        let text =
            std::fs::read_to_string("/home/projects/ia/tts-prueba/scripts/texto_complejo.txt")
                .expect("Texto local de prueba");
        let _ = normalize("Calentamiento", &Reglas::default());
        let start = std::time::Instant::now();
        for _ in 0..100 {
            let _ = normalize(&text, &Reglas::default());
        }
        let elapsed = start.elapsed() / 100;
        eprintln!("Texto complejo: {elapsed:?}");
        assert!(elapsed.as_secs_f64() < 0.002);
        let input = text.repeat(40).chars().take(20_000).collect::<String>();
        let start = std::time::Instant::now();
        let _ = normalize(&input, &Reglas::default());
        eprintln!("20 000 caracteres: {:?}", start.elapsed());
        assert!(start.elapsed().as_secs_f64() < 0.020);
    }
}
