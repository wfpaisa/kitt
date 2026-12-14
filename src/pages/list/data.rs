//! Datos de prueba de la lista, generados sin aleatoriedad para que la
//! medición sea repetible.

pub const ROWS: usize = 10_000;
pub const ROW_HEIGHT: f32 = 32.;

/// Nombres de los colores de [`row_color`], en el mismo orden.
pub const COLOR_NAMES: [&str; 8] = [
    "Azul", "Turquesa", "Naranja", "Violeta", "Rosa", "Verde", "Índigo", "Celeste",
];

pub fn row_text(i: usize) -> String {
    const WORDS: [&str; 16] = [
        "bosque", "camino", "montaña", "cielo", "laguna", "piedra", "naranja", "arena", "campo",
        "brisa", "puente", "sendero", "puerto", "valle", "nube", "estrella",
    ];
    let mut text = format!("Fila {i:05} ·");
    let mut n = i;
    for _ in 0..7 {
        text.push(' ');
        text.push_str(WORDS[n % 16]);
        n = n / 16 + 5 * n % 16 + 3;
    }
    text
}

pub fn row_color(i: usize) -> [u8; 3] {
    [
        [45, 116, 183],
        [21, 145, 127],
        [218, 131, 42],
        [144, 91, 185],
        [196, 73, 98],
        [81, 145, 64],
        [70, 80, 151],
        [38, 152, 185],
    ][i % 8]
}
