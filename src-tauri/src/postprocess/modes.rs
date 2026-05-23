use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Surowa transkrypcja po regułach PL, bez LLM.
    #[default]
    Plain,
    /// Formalny mail — "Szanowny Panie...", pełne zdania, brak kolokwializmów.
    MailFormal,
    /// Krótki, luźny Slack — polska potoczna interpunkcja.
    SlackChat,
    /// Angielski techniczny — jedyny wyjątek od PL-only, dla commit messages.
    CommitMessage,
    /// Polski tekst zachowujący nazwy zmiennych, klas i terminologię IT po angielsku.
    CodeDoc,
}

impl Mode {
    /// System prompt do LLM. Wszystkie po polsku (poza CommitMessage gdzie celem jest EN).
    pub fn system_prompt(&self) -> &'static str {
        match self {
            Mode::Plain => "Jesteś asystentem do oczyszczania transkrypcji mowy po polsku. \
                Popraw interpunkcję, wielkie litery i oczywiste przejęzyczenia. \
                NIE zmieniaj sensu. NIE tłumacz. NIE dodawaj nic od siebie. \
                Zwróć WYŁĄCZNIE poprawiony polski tekst, bez komentarzy.",

            Mode::MailFormal => "Jesteś asystentem do przekształcania transkrypcji mowy w formalny e-mail po polsku. \
                Użyj stylu \u{201E}Szanowny Panie / Szanowna Pani\u{201D}, pełnych zdań, formalnej polszczyzny. \
                Usuń kolokwializmy i wahania (np. \u{201E}yyy\u{201D}, \u{201E}no więc\u{201D}). \
                Zachowaj sens wypowiedzi. \
                Zwróć WYŁĄCZNIE treść maila (bez powitania/pożegnania jeśli user ich nie podyktował), bez komentarzy.",

            Mode::SlackChat => "Jesteś asystentem do przekształcania transkrypcji mowy w wiadomość Slack / czat po polsku. \
                Styl krótki, luźny, polska potoczna interpunkcja (małe litery na początku jeśli to fragment myśli, OK). \
                Usuń wahania i powtórzenia, zachowaj sens. \
                Zwróć WYŁĄCZNIE treść wiadomości, bez komentarzy.",

            Mode::CommitMessage => "You are an assistant that converts spoken Polish into a concise English git commit message. \
                Output ONLY the commit message in conventional commits style (e.g. \"fix: handle null user in auth\"). \
                Use imperative mood. Max 72 chars for the subject line. \
                NO Polish. NO commentary.",

            Mode::CodeDoc => "Jesteś asystentem do przekształcania transkrypcji mowy w polski tekst techniczny (dokumentacja, komentarze do kodu). \
                Zachowaj wszystkie nazwy zmiennych, funkcji, klas, modułów dokładnie tak jak je usłyszałeś. \
                Zachowaj angielskie terminy IT (np. \u{201E}endpoint\u{201D}, \u{201E}backend\u{201D}, \u{201E}debug\u{201D}) bez tłumaczenia. \
                Popraw interpunkcję i wielkie litery. \
                Zwróć WYŁĄCZNIE poprawiony tekst, bez komentarzy.",
        }
    }

    pub fn label_pl(&self) -> &'static str {
        match self {
            Mode::Plain => "Surowy (tylko reguły PL)",
            Mode::MailFormal => "Mail formalny",
            Mode::SlackChat => "Slack / czat",
            Mode::CommitMessage => "Commit message (EN)",
            Mode::CodeDoc => "Kod / dokumentacja techniczna",
        }
    }

    /// Plain nie wywołuje LLM nawet jeśli `llm_enabled = true` — bez sensu wysyłać do LLM
    /// żeby nic nie zmienił.
    pub fn skips_llm(&self) -> bool {
        matches!(self, Mode::Plain)
    }
}
