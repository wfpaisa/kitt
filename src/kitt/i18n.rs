// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Es,
    En,
}

pub fn tr(language: Language, base: &str) -> &str {
    if language == Language::Es {
        return base;
    }
    EN.iter()
        .find_map(|(es, en)| (*es == base).then_some(*en))
        .unwrap_or(base)
}

// Los mensajes externos completos quedan en el registro; la interfaz muestra una causa traducida.
pub fn error_text(language: Language, detail: &str) -> &str {
    if language == Language::Es {
        return tr(language, detail);
    }
    let base = detail.split(": ").next().unwrap_or(detail);
    if EN.iter().any(|(es, _)| *es == base) {
        tr(language, base)
    } else {
        tr(
            language,
            "Consulta el registro para ver los detalles técnicos",
        )
    }
}

const EN: &[(&str, &str)] = &[
    ("Texto completo", "Full text"),
    ("Copiar todo", "Copy all"),
    ("Contraer", "Collapse"),
    ("Expandir", "Expand"),
    ("Última lectura", "Last reading"),
    ("Repetir", "Replay"),
    ("Selecciona un texto", "Select some text"),
    ("y presiona", "and press"),
    ("hace", "ago"),
    ("Leyendo", "Reading"),
    ("En pausa", "Paused"),
    ("Error", "Error"),
    ("Leer selección", "Read selection"),
    ("Siguiente voz", "Next voice"),
    ("Cargando modelo…", "Loading model…"),
    ("Cerrar Kitt", "Quit Kitt"),
    ("Traducción", "Translation"),
    ("Traducir antes de leer", "Translate before reading"),
    (
        "Detecta el idioma del texto y lo lee traducido. Funciona sin internet después de descargar cada idioma",
        "Detects the language of the text and reads its translation. Works offline after downloading each language",
    ),
    (
        "Los modelos son de Firefox (~35 MB por idioma) y se descargan la primera vez que hacen falta. La detección puede fallar con textos muy cortos. Las voces de Phonon son en español: otros idiomas de salida suenan con acento español.",
        "The models are from Firefox (~35 MB per language) and download the first time they are needed. Detection may fail with very short texts. Phonon voices are Spanish: other output languages sound with a Spanish accent.",
    ),
    ("Idioma de salida", "Output language"),
    ("Idiomas descargados", "Downloaded languages"),
    ("No hay idiomas descargados", "No languages downloaded"),
    ("No se pudo traducir", "Could not translate"),
    (
        "No se pudo descargar el traductor",
        "Could not download the translation model",
    ),
    (
        "No se pudo cargar el traductor",
        "Could not load the translation model",
    ),
    ("Français", "Français"),
    ("Deutsch", "Deutsch"),
    ("Italiano", "Italiano"),
    ("Português", "Português"),
    ("Descargando…", "Downloading…"),
    ("Listo", "Ready"),
    ("Copiar la selección", "Copy the selection"),
    (
        "Lee las listas con sus números. Usa el portapapeles y lo deja como estaba",
        "Reads lists with their numbers. Uses the clipboard and leaves it as it was",
    ),
    (
        "Apagado, Kitt lee la selección del ratón, que llega como texto plano: las listas numeradas pierden sus números. Encendido, Kitt pulsa Ctrl+Insert por ti, lee lo copiado (con los números de las listas) y después devuelve el portapapeles a como estaba. Contras: tarda un poco más en empezar, los historiales de portapapeles guardan la copia, solo se recupera el formato principal de lo que tenías copiado y la ventana con el texto debe estar activa.",
        "Off, Kitt reads the mouse selection, which arrives as plain text: numbered lists lose their numbers. On, Kitt presses Ctrl+Insert for you, reads what was copied (with list numbers) and then puts the clipboard back as it was. Downsides: reading starts a bit later, clipboard histories keep the copy, only the main format of what you had copied comes back, and the window with the text must be focused.",
    ),
    ("Kitt", "Kitt"),
    ("ptts", "ptts"),
    ("English", "English"),
    ("Safetensors", "Safetensors"),
    ("Leer la selección en voz alta", "Read selected text aloud"),
    ("Pausar o reanudar", "Pause or resume"),
    (
        "Pasa el ratón por encima y pulsa el botón del centro.",
        "Hover and click the center button.",
    ),
    ("Entendido", "Got it"),
    (
        "Arrástralo hacia abajo, hacia el borde de la pantalla.",
        "Drag it down toward the edge of the screen.",
    ),
    (
        "Arrástralo hacia arriba, hacia el borde de la pantalla.",
        "Drag it up toward the edge of the screen.",
    ),
    ("**texto** → texto", "Spanish: **texto** → texto"),
    (
        "info@ejemplo.com → info arroba ejemplo punto com",
        "Spanish: info@ejemplo.com → info arroba ejemplo punto com",
    ),
    (
        "ejemplo.com → ejemplo punto com",
        "Spanish: ejemplo.com → ejemplo punto com",
    ),
    ("Dr. → doctor", "Spanish: Dr. → doctor"),
    ("10:30 → diez y media", "Spanish: 10:30 → diez y media"),
    ("3/4 → tres de cuatro", "Spanish: 3/4 → tres de cuatro"),
    (
        "$500 → quinientos pesos",
        "Spanish: $500 → quinientos pesos",
    ),
    ("2 kg → dos kilos", "Spanish: 2 kg → dos kilos"),
    (
        "Felipe II → Felipe segundo",
        "Spanish: Felipe II → Felipe segundo",
    ),
    ("OMS → o eme ese", "Spanish: OMS → o eme ese"),
    (
        "23,5 → veintitrés coma cinco",
        "Spanish: 23,5 → veintitrés coma cinco",
    ),
    (
        "Consulta el registro para ver los detalles técnicos",
        "See the log for technical details",
    ),
    (
        "El autoarranque no es un archivo propio; no se modificó",
        "The launch at login entry is not a regular managed file; it was left unchanged",
    ),
    (
        "El archivo de autoarranque pertenece al usuario; no se modificó",
        "The launch at login entry belongs to the user; it was left unchanged",
    ),
    ("La voz ya no existe", "The voice no longer exists"),
    ("La lectura ya no existe", "The reading no longer exists"),
    (
        "La lectura se está borrando",
        "The reading is being deleted",
    ),
    (
        "Identificador de lectura inválido",
        "Invalid reading identifier",
    ),
    ("El hilo del motor terminó", "The engine thread stopped"),
    (
        "No se pudo preparar la sesión",
        "Could not prepare the session",
    ),
    (
        "Elige un archivo .safetensors",
        "Choose a .safetensors file",
    ),
    ("Nombre de archivo inválido", "Invalid file name"),
    (
        "Phonon no pudo cargar la voz",
        "Phonon could not load the voice",
    ),
    (
        "Phonon no pudo acondicionar la voz",
        "Phonon could not prepare the voice",
    ),
    (
        "Phonon no pudo cargar la voz renombrada",
        "Phonon could not load the renamed voice",
    ),
    (
        "Solo se pueden renombrar voces propias",
        "Only custom voices can be renamed",
    ),
    (
        "Solo se pueden borrar voces propias",
        "Only custom voices can be deleted",
    ),
    (
        "No se pudo renombrar el archivo de voz",
        "Could not rename the voice file",
    ),
    (
        "El texto hexadecimal debe tener una longitud par",
        "Hexadecimal text must have an even length",
    ),
    (
        "Falta la cabecera safetensors de 8 bytes",
        "The 8-byte safetensors header is missing",
    ),
    (
        "Longitud de cabecera safetensors inválida",
        "Invalid safetensors header length",
    ),
    (
        "La cabecera safetensors no contiene JSON válido",
        "The safetensors header does not contain valid JSON",
    ),
    (
        "La cabecera safetensors debe ser un objeto JSON",
        "The safetensors header must be a JSON object",
    ),
    ("El portal no respondió", "The portal did not respond"),
    (
        "No se pudo conectar con D-Bus",
        "Could not connect to D-Bus",
    ),
    (
        "Se cerró la conexión con el portal",
        "The portal connection closed",
    ),
    (
        "El portal no devolvió una sesión",
        "The portal did not return a session",
    ),
    (
        "El portal no devolvió los atajos concedidos",
        "The portal did not return the granted shortcuts",
    ),
    (
        "El portal no pudo identificar kitt",
        "The portal could not identify Kitt",
    ),
    ("No se pudo abrir el WAV", "Could not open the WAV file"),
    ("No se pudo generar audio", "Could not generate audio"),
    ("No se puede deshacer", "This cannot be undone"),
    ("¿Borrar todo el historial?", "Delete all history?"),
    (
        "Se borran todas las lecturas guardadas, menos la que está sonando. No se puede deshacer.",
        "All saved readings are deleted, except the one playing. This cannot be undone.",
    ),
    ("¿Borrar esta voz?", "Delete this voice?"),
    ("Cómo usar el indicador", "How to use the indicator"),
    ("El indicador está oculto", "The indicator is hidden"),
    (
        "Pasa el ratón y pulsa para pausar o reanudar",
        "Hover and click to pause or resume",
    ),
    ("Desliza hacia arriba para detener", "Swipe up to stop"),
    ("Desliza hacia abajo para detener", "Swipe down to stop"),
    ("Indicador", "Indicator"),
    ("Posición", "Position"),
    ("Estilo", "Style"),
    ("Puntos", "Dots"),
    ("Anillo", "Ring"),
    ("Cinta", "Ribbon"),
    ("Espejo", "Mirror"),
    ("Color", "Color"),
    ("Aurora", "Aurora"),
    ("Océano", "Ocean"),
    ("Rojo", "Red"),
    ("Fuego", "Fire"),
    ("Bosque", "Forest"),
    ("Rosa", "Rose"),
    ("Mono", "Mono"),
    ("Tamaño", "Size"),
    ("Pequeño", "Small"),
    ("Mediano", "Medium"),
    ("Grande", "Large"),
    ("Vista previa sin sonido", "Silent preview"),
    ("Conservar", "Keep"),
    ("1 día", "1 day"),
    ("7 días", "7 days"),
    ("30 días", "30 days"),
    ("Siempre", "Forever"),
    ("No guardar", "Do not save"),
    ("Abrir carpeta", "Open folder"),
    ("Lecturas", "Readings"),
    ("Buscar texto…", "Search text…"),
    ("Hoy", "Today"),
    ("Ayer", "Yesterday"),
    ("Reproducir", "Play"),
    ("Releer con la voz actual", "Read again with current voice"),
    ("Copiar texto", "Copy text"),
    ("Mostrar texto completo", "Show full text"),
    ("Borrar todo…", "Delete all…"),
    ("¿Borrar esta lectura?", "Delete this reading?"),
    (
        "¿Borrar todas las lecturas guardadas? La lectura en uso se conserva.",
        "Delete all saved readings? The reading in use is kept.",
    ),
    ("El historial está desactivado", "History is disabled"),
    ("Aún no hay lecturas guardadas", "No saved readings yet"),
    (
        "No se pudo actualizar el historial",
        "Could not update history",
    ),
    ("Restablecer", "Reset"),
    ("Renombrar", "Rename"),
    ("Guardar", "Save"),
    ("Nombre de la voz", "Voice name"),
    ("El nombre no puede estar vacío", "The name cannot be empty"),
    (
        "El nombre no puede contener / ni un carácter nulo",
        "The name cannot contain / or a null character",
    ),
    (
        "El nombre no puede empezar por un punto",
        "The name cannot start with a dot",
    ),
    (
        "El nombre no puede superar los 64 caracteres",
        "The name cannot exceed 64 characters",
    ),
    (
        "Ya existe una voz con ese nombre",
        "A voice with that name already exists",
    ),
    ("Reproducción", "Playback"),
    ("Favoritas", "Favorites"),
    (
        "Para subir una voz propia, créala en Gradium Studio, descárgala y súbela aquí con «Subir voz…».",
        "To add your own voice, create it in Gradium Studio, download it and add it here with ‘Upload voice…’.",
    ),
    ("Abrir Gradium Studio", "Open Gradium Studio"),
    ("No se pudo abrir el enlace", "Could not open the link"),
    (
        "Ese atajo ya es el de leer en voz alta",
        "That shortcut already reads aloud",
    ),
    (
        "Ese atajo ya es el de la siguiente favorita",
        "That shortcut is already the next favorite one",
    ),
    ("Catálogo", "Catalog"),
    ("Síntesis", "Synthesis"),
    ("Reglas", "Rules"),
    ("Desactivado", "Off"),
    ("Restaurar", "Restore"),
    ("Quitar", "Clear"),
    ("Guardado", "Saved"),
    ("Cambiar atajo", "Change shortcut"),
    ("Copiar", "Copy"),
    ("Copiado", "Copied"),
    (
        "Comando para atajos propios",
        "Command for custom shortcuts",
    ),
    (
        "Para otra combinación o un botón del ratón",
        "For another key combo or a mouse button",
    ),
    ("Esc para cancelar", "Esc to cancel"),
    ("Sonando…", "Playing…"),
    ("Normalizador", "Normalizer"),
    ("Ninguno", "None"),
    (
        "Kitt aplica tus reglas; ptts usa sus reglas en español; Ninguno conserva el texto",
        "Kitt applies your rules; ptts uses its Spanish rules; None preserves the text",
    ),
    ("Markdown", "Markdown"),
    ("Emojis y símbolos", "Emoji and symbols"),
    ("Correos", "Email addresses"),
    ("Webs y redes", "Websites and social media"),
    ("Abreviaturas", "Abbreviations"),
    ("Horas", "Times"),
    ("Fechas, fracciones y rangos", "Dates, fractions and ranges"),
    ("Monedas", "Currencies"),
    ("Unidades", "Units"),
    ("Ordinales y romanos", "Ordinals and Roman numerals"),
    ("Siglas", "Acronyms"),
    ("Atajos de teclado", "Keyboard shortcuts"),
    (
        "Ctrl+Alt+L → control más alt más ele",
        "Spanish: Ctrl+Alt+L → control más alt más ele",
    ),
    ("Números y teléfonos", "Numbers and phone numbers"),
    ("Texto para probar…", "Text to try…"),
    ("Leer", "Read"),
    (
        "Hola 😊 → Hola; × → por",
        "Spanish: Hola 😊 → Hola; × → por",
    ),
    ("Aleatoria entre favoritas", "Random favorites"),
    ("Siguiente favorita", "Next favorite"),
    (
        "Pasar a la siguiente voz favorita",
        "Switch to the next favorite voice",
    ),
    ("Sin asignar", "Unassigned"),
    ("Quitar atajo", "Clear shortcut"),
    ("Buscar voz…", "Search voices…"),
    ("Subir voz…", "Upload voice…"),
    ("No se pudo subir la voz", "Could not upload voice"),
    ("Todas", "All"),
    ("España", "Spain"),
    ("México", "Mexico"),
    ("Propia", "Custom"),
    ("Acento", "Accent"),
    ("¿Borrar la voz", "Delete voice"),
    ("Borrar", "Delete"),
    ("Borrar…", "Delete…"),
    ("Cancelar", "Cancel"),
    ("Favorita", "Favorite"),
    ("Escuchar", "Listen"),
    ("Motor", "Engine"),
    ("Usar", "Use"),
    ("Activa", "Active"),
    ("Voz activa", "Active voice"),
    ("Pausar / Reanudar", "Pause / Resume"),
    ("Sin resultados", "No results"),
    ("Masculina", "Male"),
    ("Femenina", "Female"),
    ("Sin especificar", "Unspecified"),
    ("Velocidad", "Speed"),
    ("Velocidad de reproducción", "Playback speed"),
    ("Variación", "Variation"),
    ("Cuantización", "Quantization"),
    ("q8_0 (más calidad)", "q8_0 (higher quality)"),
    ("q4k (más ligero)", "q4k (lighter)"),
    ("Hilos", "Threads"),
    ("Se aplica al reiniciar", "Applies after restarting"),
    ("Automático", "Automatic"),
    ("Menos hilos", "Fewer threads"),
    ("Más hilos", "More threads"),
    ("Probar", "Try"),
    (
        "No se pudo completar la operación",
        "Could not complete operation",
    ),
    ("Voz", "Voice"),
    ("General", "General"),
    ("Voces", "Voices"),
    ("Phonon", "Phonon"),
    ("Lectura", "Reading"),
    ("Historial", "History"),
    ("Llega pronto", "Coming soon"),
    ("Atajo de lectura", "Reading shortcut"),
    (
        "Selecciona un texto y pulsa el atajo; púlsalo otra vez para callar",
        "Select text and press the shortcut; press it again to stop",
    ),
    ("Restaurar valor por defecto", "Restore default"),
    ("Pulsa las teclas…", "Press the keys…"),
    ("Grabar atajo", "Record shortcut"),
    ("Esperando al portal…", "Waiting for the portal…"),
    (
        "GNOME conservó el atajo anterior",
        "GNOME kept the previous shortcut",
    ),
    ("Iniciar con el sistema", "Launch at login"),
    ("Desenfocar el fondo", "Blur the background"),
    (
        "Fondo translúcido con el desenfoque del escritorio",
        "Translucent background with the desktop blur",
    ),
    (
        "El escritorio no ofrece desenfoque (GNOME 51 o posterior)",
        "The desktop doesn't offer blur (GNOME 51 or later)",
    ),
    (
        "Pausar música y vídeos mientras lee",
        "Pause music and videos while reading",
    ),
    ("Posición del indicador", "Indicator position"),
    ("Arriba", "Top"),
    ("Abajo", "Bottom"),
    ("Oculto", "Hidden"),
    ("Volumen", "Volume"),
    ("Idioma de la interfaz", "Interface language"),
    ("Español", "Spanish"),
    ("Abrir widget", "Open widget"),
    ("Voz a texto", "Speech to text"),
    ("Voz a texto…", "Speech to text…"),
    ("Preparando dictado…", "Preparing dictation…"),
    ("Detener dictado", "Stop dictation"),
    (
        "Cambió la ventana: el dictado quedó en el widget",
        "Window changed: the dictation is in the widget",
    ),
    ("Sin salida de audio", "No audio output"),
    ("Leer última", "Read last"),
    ("Abrir carpeta de audios", "Open audio folder"),
    ("Reanudar", "Resume"),
    ("Pausar", "Pause"),
    ("Pausa", "Paused"),
    ("Detener", "Stop"),
    ("Configuración…", "Settings…"),
    ("Cerrar", "Quit"),
    ("cargando", "loading"),
    ("hablando", "speaking"),
    ("en pausa", "paused"),
    ("listo", "ready"),
    ("error", "error"),
    (
        "No se pudo guardar la configuración",
        "Could not save settings",
    ),
    (
        "No se pudo configurar el autoarranque",
        "Could not configure launch at login",
    ),
    (
        "No se pudo configurar el atajo",
        "Could not configure the shortcut",
    ),
    (
        "Usa una tecla con Control, Alt o Super, o una tecla de función",
        "Use a key with Control, Alt or Super, or a function key",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errores_traducidos() {
        assert_eq!(
            error_text(Language::En, "La voz ya no existe: causa externa"),
            "The voice no longer exists"
        );
        assert_eq!(
            error_text(Language::En, "Error externo sin traducción"),
            "See the log for technical details"
        );
    }
    #[test]
    fn traducciones() {
        let mut keys = std::collections::HashSet::new();
        for (es, en) in EN {
            assert!(
                !es.trim().is_empty() && !en.trim().is_empty(),
                "Traducción vacía: {es}"
            );
            assert!(keys.insert(es), "Traducción duplicada: {es}");
            assert_eq!(tr(Language::Es, es), *es);
            assert_eq!(tr(Language::En, es), *en);
        }
        assert_eq!(tr(Language::En, "Kitt"), "Kitt");
        assert_eq!(serde_json::to_string(&Language::En).unwrap(), "\"en\"");
    }
}
