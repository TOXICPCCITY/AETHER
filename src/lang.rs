//! Language + region knowledge for AETHER.
//!
//! Music files are inconsistent about tagging language, so this module keeps a
//! curated ISO-639 table with a default macro-region per language, plus a
//! genre-based fallback used when a file carries no language tag at all.

pub struct Lang {
    pub code: &'static str,
    pub name: &'static str,
    pub native: &'static str,
    pub flag: &'static str,
    pub region: &'static str,
}

pub const LANGS: &[Lang] = &[
    Lang { code: "hi", name: "Hindi", native: "हिन्दी", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "ta", name: "Tamil", native: "தமிழ்", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "te", name: "Telugu", native: "తెలుగు", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "kn", name: "Kannada", native: "ಕನ್ನಡ", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "ml", name: "Malayalam", native: "മലയാളം", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "bn", name: "Bengali", native: "বাংলা", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "pa", name: "Punjabi", native: "ਪੰਜਾਬੀ", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "mr", name: "Marathi", native: "मराठी", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "gu", name: "Gujarati", native: "ગુજરાતી", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "ur", name: "Urdu", native: "اردو", flag: "🇵🇰", region: "south_asia" },
    Lang { code: "ne", name: "Nepali", native: "नेपाली", flag: "🇳🇵", region: "south_asia" },
    Lang { code: "si", name: "Sinhala", native: "සිංහල", flag: "🇱🇰", region: "south_asia" },
    Lang { code: "en", name: "English", native: "English", flag: "🌍", region: "global" },
    Lang { code: "ko", name: "Korean", native: "한국어", flag: "🇰🇷", region: "east_asia" },
    Lang { code: "ja", name: "Japanese", native: "日本語", flag: "🇯🇵", region: "east_asia" },
    Lang { code: "zh", name: "Chinese", native: "中文", flag: "🇨🇳", region: "east_asia" },
    Lang { code: "yue", name: "Cantonese", native: "粵語", flag: "🇭🇰", region: "east_asia" },
    Lang { code: "mn", name: "Mongolian", native: "Монгол", flag: "🇲🇳", region: "east_asia" },
    Lang { code: "th", name: "Thai", native: "ไทย", flag: "🇹🇭", region: "southeast_asia" },
    Lang { code: "vi", name: "Vietnamese", native: "Tiếng Việt", flag: "🇻🇳", region: "southeast_asia" },
    Lang { code: "id", name: "Indonesian", native: "Bahasa Indonesia", flag: "🇮🇩", region: "southeast_asia" },
    Lang { code: "ms", name: "Malay", native: "Bahasa Melayu", flag: "🇲🇾", region: "southeast_asia" },
    Lang { code: "tl", name: "Filipino", native: "Filipino", flag: "🇵🇭", region: "southeast_asia" },
    Lang { code: "km", name: "Khmer", native: "ខ្មែរ", flag: "🇰🇭", region: "southeast_asia" },
    Lang { code: "es", name: "Spanish", native: "Español", flag: "🇪🇸", region: "latin_america" },
    Lang { code: "pt", name: "Portuguese", native: "Português", flag: "🇧🇷", region: "latin_america" },
    Lang { code: "fr", name: "French", native: "Français", flag: "🇫🇷", region: "europe" },
    Lang { code: "de", name: "German", native: "Deutsch", flag: "🇩🇪", region: "europe" },
    Lang { code: "it", name: "Italian", native: "Italiano", flag: "🇮🇹", region: "europe" },
    Lang { code: "ru", name: "Russian", native: "Русский", flag: "🇷🇺", region: "europe" },
    Lang { code: "pl", name: "Polish", native: "Polski", flag: "🇵🇱", region: "europe" },
    Lang { code: "nl", name: "Dutch", native: "Nederlands", flag: "🇳🇱", region: "europe" },
    Lang { code: "sv", name: "Swedish", native: "Svenska", flag: "🇸🇪", region: "europe" },
    Lang { code: "no", name: "Norwegian", native: "Norsk", flag: "🇳🇴", region: "europe" },
    Lang { code: "da", name: "Danish", native: "Dansk", flag: "🇩🇰", region: "europe" },
    Lang { code: "fi", name: "Finnish", native: "Suomi", flag: "🇫🇮", region: "europe" },
    Lang { code: "el", name: "Greek", native: "Ελληνικά", flag: "🇬🇷", region: "europe" },
    Lang { code: "uk", name: "Ukrainian", native: "Українська", flag: "🇺🇦", region: "europe" },
    Lang { code: "cs", name: "Czech", native: "Čeština", flag: "🇨🇿", region: "europe" },
    Lang { code: "sk", name: "Slovak", native: "Slovenčina", flag: "🇸🇰", region: "europe" },
    Lang { code: "hu", name: "Hungarian", native: "Magyar", flag: "🇭🇺", region: "europe" },
    Lang { code: "ro", name: "Romanian", native: "Română", flag: "🇷🇴", region: "europe" },
    Lang { code: "bg", name: "Bulgarian", native: "Български", flag: "🇧🇬", region: "europe" },
    Lang { code: "sr", name: "Serbian", native: "Српски", flag: "🇷🇸", region: "europe" },
    Lang { code: "hr", name: "Croatian", native: "Hrvatski", flag: "🇭🇷", region: "europe" },
    Lang { code: "ca", name: "Catalan", native: "Català", flag: "🇪🇸", region: "europe" },
    Lang { code: "ga", name: "Irish", native: "Gaeilge", flag: "🇮🇪", region: "europe" },
    Lang { code: "tr", name: "Turkish", native: "Türkçe", flag: "🇹🇷", region: "middle_east" },
    Lang { code: "ar", name: "Arabic", native: "العربية", flag: "🇸🇦", region: "middle_east" },
    Lang { code: "fa", name: "Persian", native: "فارسی", flag: "🇮🇷", region: "middle_east" },
    Lang { code: "he", name: "Hebrew", native: "עברית", flag: "🇮🇱", region: "middle_east" },
    Lang { code: "ku", name: "Kurdish", native: "Kurdî", flag: "🇮🇶", region: "middle_east" },
    Lang { code: "az", name: "Azerbaijani", native: "Azərbaycan", flag: "🇦🇿", region: "middle_east" },
    Lang { code: "sw", name: "Swahili", native: "Kiswahili", flag: "🇰🇪", region: "africa" },
    Lang { code: "yo", name: "Yoruba", native: "Yorùbá", flag: "🇳🇬", region: "africa" },
    Lang { code: "ig", name: "Igbo", native: "Igbo", flag: "🇳🇬", region: "africa" },
    Lang { code: "ha", name: "Hausa", native: "Hausa", flag: "🇳🇬", region: "africa" },
    Lang { code: "am", name: "Amharic", native: "አማርኛ", flag: "🇪🇹", region: "africa" },
    Lang { code: "zu", name: "Zulu", native: "isiZulu", flag: "🇿🇦", region: "africa" },
    Lang { code: "so", name: "Somali", native: "Soomaali", flag: "🇸🇴", region: "africa" },
    Lang { code: "mg", name: "Malagasy", native: "Malagasy", flag: "🇲🇬", region: "africa" },
    Lang { code: "mi", name: "Māori", native: "Māori", flag: "🇳🇿", region: "oceania" },
    Lang { code: "hi-in", name: "Hinglish", native: "Hinglish", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "af", name: "Afrikaans", native: "Afrikaans", flag: "🇿🇦", region: "africa" },
    Lang { code: "sq", name: "Albanian", native: "Shqip", flag: "🇦🇱", region: "europe" },
    Lang { code: "hy", name: "Armenian", native: "Հայերեն", flag: "🇦🇲", region: "middle_east" },
    Lang { code: "eu", name: "Basque", native: "Euskara", flag: "🇪🇸", region: "europe" },
    Lang { code: "be", name: "Belarusian", native: "Беларуская", flag: "🇧🇾", region: "europe" },
    Lang { code: "bs", name: "Bosnian", native: "Bosanski", flag: "🇧🇦", region: "europe" },
    Lang { code: "et", name: "Estonian", native: "Eesti", flag: "🇪🇪", region: "europe" },
    Lang { code: "ka", name: "Georgian", native: "ქართული", flag: "🇬🇪", region: "middle_east" },
    Lang { code: "is", name: "Icelandic", native: "Íslenska", flag: "🇮🇸", region: "europe" },
    Lang { code: "lv", name: "Latvian", native: "Latviešu", flag: "🇱🇻", region: "europe" },
    Lang { code: "lt", name: "Lithuanian", native: "Lietuvių", flag: "🇱🇹", region: "europe" },
    Lang { code: "mk", name: "Macedonian", native: "Македонски", flag: "🇲🇰", region: "europe" },
    Lang { code: "mt", name: "Maltese", native: "Malti", flag: "🇲🇹", region: "europe" },
    Lang { code: "ps", name: "Pashto", native: "پښتو", flag: "🇦🇫", region: "middle_east" },
    Lang { code: "sd", name: "Sindhi", native: "सिन्धी", flag: "🇵🇰", region: "south_asia" },
    Lang { code: "ks", name: "Kashmiri", native: "कश्मीरी", flag: "🇮🇳", region: "south_asia" },
    Lang { code: "kk", name: "Kazakh", native: "Қазақ", flag: "🇰🇿", region: "central_asia" },
    Lang { code: "uz", name: "Uzbek", native: "Oʻzbek", flag: "🇺🇿", region: "central_asia" },
    Lang { code: "tg", name: "Tajik", native: "Тоҷикӣ", flag: "🇹🇯", region: "central_asia" },
    Lang { code: "ky", name: "Kyrgyz", native: "Кыргыз", flag: "🇰🇬", region: "central_asia" },
    Lang { code: "sl", name: "Slovenian", native: "Slovenščina", flag: "🇸🇮", region: "europe" },
    Lang { code: "eo", name: "Esperanto", native: "Esperanto", flag: "🌐", region: "global" },
    Lang { code: "la", name: "Latin", native: "Latina", flag: "🇮🇹", region: "europe" },
    Lang { code: "lo", name: "Lao", native: "ລາວ", flag: "🇱🇦", region: "southeast_asia" },
    Lang { code: "my", name: "Burmese", native: "မြန်မာ", flag: "🇲🇲", region: "southeast_asia" },
];

pub struct Region {
    pub key: &'static str,
    pub name: &'static str,
    pub flag: &'static str,
    pub blurb: &'static str,
}

pub const REGIONS: &[Region] = &[
    Region { key: "global", name: "Global", flag: "🌍", blurb: "Borderless hits and international crossovers" },
    Region { key: "south_asia", name: "South Asia", flag: "🇮🇳", blurb: "Bollywood, Kollywood, Tollywood, Indipop and beyond" },
    Region { key: "east_asia", name: "East Asia", flag: "🇰🇷", blurb: "K-pop, J-pop, C-pop and city pop" },
    Region { key: "southeast_asia", name: "Southeast Asia", flag: "🇹🇭", blurb: "Thai, Vietnamese, Indonesian and Filipino sound" },
    Region { key: "latin_america", name: "Latin America", flag: "🇧🇷", blurb: "Reggaetón, funk, sertanejo, bachata and more" },
    Region { key: "europe", name: "Europe", flag: "🇪🇺", blurb: "Eurodance, EDM, chanson, fado and folk" },
    Region { key: "middle_east", name: "Middle East & North Africa", flag: "🇸🇦", blurb: "Arabic pop, Turkish hits, Persian and Amazigh" },
    Region { key: "africa", name: "Africa", flag: "🇳🇬", blurb: "Afrobeats, amapiano, highlife and Afro house" },
    Region { key: "north_america", name: "North America", flag: "🇺🇸", blurb: "Hip-hop, pop, rock, phonk and gamer anthems" },
    Region { key: "oceania", name: "Oceania", flag: "🇦🇺", blurb: "Australian and Pasifika music" },
    Region { key: "central_asia", name: "Central Asia", flag: "🇰🇿", blurb: "Kazakh, Uzbek and Kyrgyz music" },
];

/// Map ISO-639-2 (3-letter) codes used by ID3 `TLAN` onto our 2-letter codes.
pub fn normalize_code(code: &str) -> String {
    let c = code.trim().to_ascii_lowercase();
    let three: &[(&str, &str)] = &[
        ("eng", "en"), ("tam", "ta"), ("tel", "te"), ("kan", "kn"), ("mal", "ml"),
        ("hin", "hi"), ("pan", "pa"), ("mar", "mr"), ("guj", "gu"), ("ben", "bn"),
        ("urd", "ur"), ("nep", "ne"), ("sin", "si"), ("kor", "ko"), ("jpn", "ja"),
        ("zho", "zh"), ("cmn", "zh"), ("yue", "yue"), ("mon", "mn"), ("spa", "es"),
        ("por", "pt"), ("fra", "fr"), ("fre", "fr"), ("deu", "de"), ("ger", "de"),
        ("ita", "it"), ("rus", "ru"), ("pol", "pl"), ("nld", "nl"), ("dut", "nl"),
        ("swe", "sv"), ("nor", "no"), ("nno", "no"), ("dan", "da"), ("fin", "fi"),
        ("ell", "el"), ("gre", "el"), ("ukr", "uk"), ("ces", "cs"), ("cze", "cs"),
        ("slk", "sk"), ("hun", "hu"), ("ron", "ro"), ("rum", "ro"), ("bul", "bg"),
        ("srp", "sr"), ("hrv", "hr"), ("cat", "ca"), ("gle", "ga"), ("tur", "tr"),
        ("ara", "ar"), ("fas", "fa"), ("per", "fa"), ("heb", "he"), ("kur", "ku"),
        ("aze", "az"), ("swa", "sw"), ("yor", "yo"), ("ibo", "ig"), ("hau", "ha"),
        ("amh", "am"), ("zul", "zu"), ("som", "so"), ("mlg", "mg"), ("mri", "mi"),
        ("tha", "th"), ("vie", "vi"), ("ind", "id"), ("msa", "ms"), ("may", "ms"),
        ("fil", "tl"), ("khm", "km"), ("lao", "lo"), ("mya", "my"), ("kat", "ka"),
        ("kaz", "kk"), ("uzb", "uz"), ("tgk", "tg"), ("kir", "ky"), ("kqg", "ky"),
        ("epo", "eo"), ("lat", "la"), ("lao", "lo"), ("mya", "my"), ("bur", "my"),
        ("afr", "af"), ("alb", "sq"), ("sqi", "sq"), ("arm", "hy"), ("hye", "hy"),
        ("baq", "eu"), ("eus", "eu"), ("bel", "be"), ("bos", "bs"), ("est", "et"),
        ("geo", "ka"), ("kat", "ka"), ("ice", "is"), ("lav", "lv"), ("lit", "lt"),
        ("mac", "mk"), ("mlt", "mt"), ("pus", "ps"), ("snd", "sd"), ("kas", "ks"),
        ("slv", "sl"), ("nno", "no"), ("nob", "no"),
    ];
    for (from, to) in three {
        if c == *from {
            return to.to_string();
        }
    }
    c
}

pub fn lang(code: &str) -> Option<&'static Lang> {
    let c = normalize_code(code);
    LANGS.iter().find(|l| l.code == c)
}

pub fn lang_name(code: &str) -> String {
    lang(code).map(|l| l.name.to_string()).unwrap_or_else(|| {
        if code.trim().is_empty() {
            "Unknown".to_string()
        } else {
            code.trim().to_string()
        }
    })
}

pub fn lang_flag(code: &str) -> &'static str {
    lang(code).map(|l| l.flag).unwrap_or("🎵")
}

pub fn region_for_lang(code: &str) -> &'static str {
    lang(code).map(|l| l.region).unwrap_or("global")
}

pub fn region(key: &str) -> Option<&'static Region> {
    REGIONS.iter().find(|r| r.key == key)
}

pub fn region_name(key: &str) -> String {
    region(key).map(|r| r.name.to_string()).unwrap_or_else(|| {
        if key.trim().is_empty() {
            "Everything".to_string()
        } else {
            key.trim().to_string()
        }
    })
}

pub fn region_flag(key: &str) -> &'static str {
    region(key).map(|r| r.flag).unwrap_or("🌐")
}

/// Region display order used by the client.
pub fn region_order() -> Vec<&'static str> {
    REGIONS.iter().map(|r| r.key).collect()
}

/// Best-effort guess from a genre string when the file has no language tag.
pub fn guess_language_from_genre(genre: &str) -> Option<&'static str> {
    let g = genre.to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| g.contains(n));
    if has(&["k-pop", "kpop", "korean"]) {
        Some("ko")
    } else if has(&["j-pop", "jpop", "japanese", "anime", "city pop", "vocaloid"]) {
        Some("ja")
    } else if has(&["c-pop", "mandopop", "cantopop", "chinese"]) {
        Some("zh")
    } else if has(&["bollywood", "hindi", "shreya", "arijit"]) {
        Some("hi")
    } else if has(&["tamil", "kollywood", "tollywood", "telugu", "kannada", "malayalam"]) {
        Some("ta")
    } else if has(&["punjabi", "bhangra", "diljit"]) {
        Some("pa")
    } else if has(&["reggaeton", "reggaetón", "latin", "salsa", "bachata", "dembow"]) {
        Some("es")
    } else if has(&["funk", "sertanejo", "fado", "bossa", "portuguese", "brazil"]) {
        Some("pt")
    } else if has(&["afrobeats", "afro house", "amapiano", "highlife"]) {
        Some("en")
    } else if has(&["french", "chanson"]) {
        Some("fr")
    } else if has(&["german", "schlager"]) {
        Some("de")
    } else if has(&["arabic", "rai", "chaabi"]) {
        Some("ar")
    } else if has(&["turkish", "türk"]) {
        Some("tr")
    } else if has(&["russian"]) {
        Some("ru")
    } else {
        None
    }
}

/// A few well-known artists used to bootstrap language detection for untagged
/// libraries. Kept intentionally small; the UI lets users override anything.
pub fn guess_language_from_artist(artist: &str) -> Option<&'static str> {
    let a = artist.to_ascii_lowercase();
    let table: &[(&str, &str)] = &[
        ("bts", "ko"), ("blackpink", "ko"), ("newjeans", "ko"), ("ive", "ko"), ("stray kids", "ko"),
        ("aespa", "ko"), ("seventeen", "ko"), ("twice", "ko"), ("jennie", "ko"), ("the weeknd", "en"),
        ("taylor swift", "en"), ("drake", "en"), ("kendrick lamar", "en"), ("billie eilish", "en"),
        ("arijit singh", "hi"), ("diljit dosanjh", "pa"), ("anirudh", "ta"), ("sid sriram", "ta"),
        ("yuvan shankar raja", "ta"), ("devi sri prasad", "te"), ("thaman", "te"),
        ("bad bunny", "es"), ("karol g", "es"), ("j balvin", "es"), ("rosalía", "es"), ("rosalia", "es"),
        ("anuel", "es"), ("oza kotha", "pt"), ("taylor", "en"),
        ("burna boy", "en"), ("wizkid", "en"), ("tems", "en"), ("rema", "en"), ("ayra starr", "en"),
        ("young thug", "en"), ("future", "en"), ("metro boomin", "en"), ("playboi carti", "en"),
        ("lil uzi vert", "en"), ("travis scott", "en"), ("kanye", "en"), ("eminem", "en"),
        ("hikaru utada", "ja"), ("yoasobi", "ja"), ("kenshi yonezu", "ja"), ("eve", "ja"),
        ("jay chou", "zh"), ("jj lin", "zh"), ("g.e.m.", "zh"), ("alexander lee", "zh"),
        ("milet", "ja"), ("ado", "ja"), ("li sa", "zh"),
        ("seventeen", "ko"), ("pasoori", "ur"), ("atif aslam", "ur"), ("rahat fateh ali khan", "ur"),
        ("bts", "ko"), ("radiohead", "en"), ("queen", "en"), ("nirvana", "en"), ("metallica", "en"),
    ];
    for (needle, code) in table {
        if a.contains(needle) {
            return Some(code);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups() {
        assert_eq!(lang_name("ta"), "Tamil");
        assert_eq!(region_for_lang("ta"), "south_asia");
        assert_eq!(lang_flag("ko"), "🇰🇷");
        assert_eq!(region_name(""), "Everything");
        assert_eq!(guess_language_from_genre("K-Pop"), Some("ko"));
        assert_eq!(guess_language_from_artist("Bad Bunny"), Some("es"));
        assert_eq!(normalize_code("ENG"), "en");
        assert_eq!(normalize_code("tam"), "ta");
        assert_eq!(lang_name("hin"), "Hindi");
        assert_eq!(region_for_lang("kaz"), "central_asia");
    }
}
