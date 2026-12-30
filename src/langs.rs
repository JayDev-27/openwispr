//! The languages TinyASR writes, and the download each one is in.

#[derive(PartialEq, Eq, Debug)]
pub struct Language {
    /// Kept in the settings.
    pub id: &'static str,
    /// What the model file calls it.
    pub code: &'static str,
    pub name: &'static str,
    /// Its name in the language itself.
    pub own: &'static str,
    pub pack: &'static str,
}
impl Language {
    /// Cleanup, spoken punctuation, lists and emoji names are written for English and Hindi speech. Elsewhere
    /// they do harm: "um" is a word in German and Portuguese.
    pub fn foreign(&self) -> bool { !matches!(self.id, "en" | "hi") }
    /// Written without spaces between words or sentences.
    pub fn unspaced(&self) -> bool { matches!(self.pack, "zh" | "yue" | "ja" | "th-lo" | "my" | "en-km") }
}

pub fn find(id: &str) -> Option<&'static Language> { ALL.iter().find(|l| l.id == id) }
/// The languages in one download.
pub fn within(pack: &str) -> impl Iterator<Item = &'static Language> + '_ { ALL.iter().filter(move |l| l.pack == pack) }

const fn l(id: &'static str, code: &'static str, name: &'static str, own: &'static str, pack: &'static str) -> Language { Language { id, code, name, own, pack } }
/// English and Hindi, then the rest by name.
#[rustfmt::skip]
pub static ALL: &[Language] = &[
    l("en", "en", "English", "English", "en-ru-uk"),
    l("hi", "hi-Deva", "Hindi", "हिन्दी", "hi-mr-ur"),
    l("af", "af", "Afrikaans", "Afrikaans", "nl-sv-no-da-is-af"),
    l("sq", "sq", "Albanian", "Shqip", "ro-sq"),
    l("am", "am", "Amharic", "አማርኛ", "am"),
    l("ar", "ar", "Arabic", "العربية", "ar"),
    l("ar-DZ", "ar-DZ", "Arabic (Algeria)", "الجزائر", "ar"),
    l("ar-EG", "ar-EG", "Arabic (Egypt)", "مصر", "ar"),
    l("ar-Gulf", "ar-Gulf", "Arabic (Gulf)", "الخليج", "ar"),
    l("ar-IQ", "ar-IQ", "Arabic (Iraq)", "العراق", "ar"),
    l("ar-Levantine", "ar-Levantine", "Arabic (Levant)", "الشام", "ar"),
    l("ar-LY", "ar-LY", "Arabic (Libya)", "ليبيا", "ar"),
    l("ar-MR", "ar-MR", "Arabic (Mauritania)", "موريتانيا", "ar"),
    l("ar-MA", "ar-MA", "Arabic (Morocco)", "المغرب", "ar"),
    l("ar-SD", "ar-SD", "Arabic (Sudan)", "السودان", "ar"),
    l("ar-TN", "ar-TN", "Arabic (Tunisia)", "تونس", "ar"),
    l("ar-YE", "ar-YE", "Arabic (Yemen)", "اليمن", "ar"),
    l("hy", "hy", "Armenian", "Հայերեն", "ka-hy"),
    l("as", "as", "Assamese", "অসমীয়া", "gu-bn-pa-si-or-as"),
    l("az", "az", "Azerbaijani", "Azərbaycanca", "tr-az"),
    l("ba", "ba", "Bashkir", "Башҡортса", "tt-ba"),
    l("be", "be", "Belarusian", "Беларуская", "be"),
    l("bn", "bn", "Bengali", "বাংলা", "bn"),
    l("bs", "bs", "Bosnian", "Bosanski", "bg-sr-hr-bs-sl-mk"),
    l("bg", "bg", "Bulgarian", "Български", "bg-sr-hr-bs-sl-mk"),
    l("my", "my", "Burmese", "မြန်မာ", "my"),
    l("yue", "yue", "Cantonese", "廣東話", "yue"),
    l("zh-Hans", "zh-Hans", "Chinese (Simplified)", "简体中文", "zh"),
    l("zh-Hant", "zh-Hant", "Chinese (Traditional)", "繁體中文", "zh"),
    l("hr", "hr", "Croatian", "Hrvatski", "bg-sr-hr-bs-sl-mk"),
    l("cs", "cs", "Czech", "Čeština", "pl-cs-sk"),
    l("da", "da", "Danish", "Dansk", "nl-sv-no-da-is-af"),
    l("nl", "nl", "Dutch", "Nederlands", "nl-sv-no-da-is-af"),
    l("et", "et", "Estonian", "Eesti", "hu-fi-et"),
    l("fi", "fi", "Finnish", "Suomi", "hu-fi-et"),
    l("fr", "fr", "French", "Français", "fr-de"),
    l("ka", "ka", "Georgian", "ქართული", "ka-hy"),
    l("de", "de", "German", "Deutsch", "fr-de"),
    l("el", "el", "Greek", "Ελληνικά", "el"),
    l("gu", "gu", "Gujarati", "ગુજરાતી", "gu-bn-pa-si-or-as"),
    l("he", "he", "Hebrew", "עברית", "he"),
    l("hu", "hu", "Hungarian", "Magyar", "hu-fi-et"),
    l("is", "is", "Icelandic", "Íslenska", "nl-sv-no-da-is-af"),
    l("id", "id", "Indonesian", "Bahasa Indonesia", "id-ms"),
    l("it", "it", "Italian", "Italiano", "en-es-it-pt"),
    l("ja", "ja", "Japanese", "日本語", "ja"),
    l("ja-Hira", "ja-Hira", "Japanese (Hiragana)", "ひらがな", "ja"),
    l("ja-Kana", "ja-Kana", "Japanese (Katakana)", "カタカナ", "ja"),
    l("kn", "kn", "Kannada", "ಕನ್ನಡ", "ta-te-kn-ml"),
    l("kk", "kk", "Kazakh", "Қазақша", "kk-ky"),
    l("km", "km", "Khmer", "ខ្មែរ", "en-km"),
    l("ko", "ko", "Korean", "한국어", "ko"),
    l("ku-Kurmanji", "ku-Kurmanji", "Kurdish (Kurmanji)", "Kurmancî", "ku"),
    l("ku-Sorani", "ku-Sorani", "Kurdish (Sorani)", "سۆرانی", "ku"),
    l("ky", "ky", "Kyrgyz", "Кыргызча", "kk-ky"),
    l("lo", "lo", "Lao", "ລາວ", "th-lo"),
    l("lv", "lv", "Latvian", "Latviešu", "lt-lv"),
    l("lt", "lt", "Lithuanian", "Lietuvių", "lt-lv"),
    l("mk", "mk", "Macedonian", "Македонски", "bg-sr-hr-bs-sl-mk"),
    l("ms", "ms", "Malay", "Bahasa Melayu", "id-ms"),
    l("ml", "ml", "Malayalam", "മലയാളം", "ta-te-kn-ml"),
    l("mr", "mr", "Marathi", "मराठी", "hi-mr-ur"),
    l("mn", "mn", "Mongolian", "Монгол", "mn"),
    l("nb", "no-Bokmål", "Norwegian (Bokmål)", "Norsk bokmål", "nl-sv-no-da-is-af"),
    l("nn", "no-Nynorsk", "Norwegian (Nynorsk)", "Norsk nynorsk", "nl-sv-no-da-is-af"),
    l("or", "or", "Odia", "ଓଡ଼ିଆ", "gu-bn-pa-si-or-as"),
    l("fa", "fa", "Persian", "فارسی", "fa"),
    l("pl", "pl", "Polish", "Polski", "pl-cs-sk"),
    l("pt", "pt", "Portuguese", "Português", "en-es-it-pt"),
    l("pa", "pa", "Punjabi", "ਪੰਜਾਬੀ", "gu-bn-pa-si-or-as"),
    l("ro", "ro", "Romanian", "Română", "ro-sq"),
    l("ru", "ru", "Russian", "Русский", "en-ru-uk"),
    l("sr", "sr", "Serbian (Cyrillic)", "Српски", "bg-sr-hr-bs-sl-mk"),
    l("sr-Latn", "sr_latn", "Serbian (Latin)", "Srpski", "bg-sr-hr-bs-sl-mk"),
    l("si", "si", "Sinhala", "සිංහල", "gu-bn-pa-si-or-as"),
    l("sk", "sk", "Slovak", "Slovenčina", "pl-cs-sk"),
    l("sl", "sl", "Slovenian", "Slovenščina", "bg-sr-hr-bs-sl-mk"),
    l("es", "es", "Spanish", "Español", "en-es-it-pt"),
    l("sv", "sv", "Swedish", "Svenska", "nl-sv-no-da-is-af"),
    l("tg", "tg", "Tajik", "Тоҷикӣ", "tg"),
    l("ta", "ta", "Tamil", "தமிழ்", "ta-te-kn-ml"),
    l("tt", "tt", "Tatar", "Татарча", "tt-ba"),
    l("te", "te", "Telugu", "తెలుగు", "ta-te-kn-ml"),
    l("th", "th", "Thai", "ไทย", "th-lo"),
    l("tr", "tr", "Turkish", "Türkçe", "tr-az"),
    l("tk", "tk", "Turkmen", "Türkmençe", "tk"),
    l("uk", "uk", "Ukrainian", "Українська", "en-ru-uk"),
    l("ur", "ur", "Urdu", "اردو", "hi-mr-ur"),
    l("uz-Cyrl", "uz-Cyrl", "Uzbek (Cyrillic)", "Ўзбекча", "uz"),
    l("uz-Latn", "uz-Latn", "Uzbek (Latin)", "Oʻzbekcha", "uz"),
    l("uz-Mixed", "uz-Latin-Russian", "Uzbek (Latin, with Russian)", "Oʻzbekcha + Русский", "uz"),
    l("vi", "vi", "Vietnamese", "Tiếng Việt", "vi"),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_has_a_download() {
        for (i, a) in ALL.iter().enumerate() {
            assert!(crate::models::spec(a.pack).is_some(), "{} needs {}", a.id, a.pack);
            assert!(ALL[i + 1..].iter().all(|b| a.id != b.id && a.name != b.name), "{} is listed twice", a.id);
        }
        for s in crate::models::specs().filter(|s| s.kind == crate::models::Kind::Pack) { assert!(within(s.id).count() > 0, "{} is never used", s.id); }
        assert!(ALL[2..].windows(2).all(|w| w[0].name < w[1].name), "sort by name");
    }
}
