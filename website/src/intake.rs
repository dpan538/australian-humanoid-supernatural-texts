//! Public catalogue projection for new, reviewed records only.
//!
//! The intake contains editorial descriptions ("a ghost outside the inn").
//! An editorial description is neither a verbatim quotation nor a new term
//! in the figure dictionary. Keep it alongside a short, searchable label.
//! Never classify a person from a query, a place, a publisher or a date.
use regex::RegexSet;
use std::sync::LazyLock;

// Specific, source-supported names precede general expressions. The legacy
// alias table still decides which short labels share a dictionary page.
const TERMS: &[(&str, &str)] = &[
    (r"fisher[’']?s ghost", "Fisher's Ghost"),
    (r"guyra (?:ghost|spook|poltergeist)", "Guyra Ghost"),
    (r"federici", "Federici"),
    (
        r"(?:virgin (?:mary|of the revelation)|our lady of the revelation)",
        "Virgin Mary",
    ),
    (r"(?:lady|woman) in white|white lady", "lady in white"),
    (r"(?:lady|woman) in black|black lady", "lady in black"),
    (r"headless (?:horseman|horsemen|rider)", "headless horseman"),
    (r"poltergeists?", "poltergeist"),
    (r"spring[- ]?heeled jack", "Spring-heeled Jack"),
    (r"men in black", "men in black"),
    (r"yowie", "Yowie"),
    (r"yowies", "yowies"),
    (r"yahoo", "Yahoo"),
    (r"hairy man", "Hairy Man"),
    (r"hairy (?:people|men)", "hairy people"),
    (r"wild man", "wild man"),
    (r"australian gorilla", "Australian gorilla"),
    (r"bunyips?", "bunyip"),
    (r"giants?", "giant"),
    (r"ogres?", "ogre"),
    (r"mephistoph(?:ilis|eles)", "Mephistopheles"),
    (r"satan", "Satan"),
    (r"devils?", "devil"),
    (r"witches", "witches"),
    (r"witch", "witch"),
    (r"wizards?", "wizard"),
    (r"sorcerers?", "sorcerer"),
    (r"sorceress(?:es)?", "sorceress"),
    (r"fairies", "fairies"),
    (r"fairy", "fairy"),
    (r"elves|elfin|elf", "elf"),
    (r"pixies?", "pixie"),
    (r"gnomes?", "gnome"),
    (r"goblins?", "goblin"),
    (r"mermaids?", "mermaid"),
    (r"dwar(?:f|ves)", "dwarf"),
    (r"genies?", "genie"),
    (r"vampires?", "vampire"),
    (r"zombies?", "zombie"),
    (r"werewol(?:f|ves)", "werewolf"),
    (r"demons?|demonic", "demon"),
    (r"angels?|angelic", "angel"),
    (r"ghosts", "ghosts"),
    (r"ghost|ghostly", "ghost"),
    (r"apparitions?", "apparition"),
    (r"spirits", "spirits"),
    (r"spirit", "spirit"),
    (r"wraiths?", "wraiths"),
    (r"spectres?|spectral", "spectre"),
    (r"phantoms?", "phantom"),
    (r"spooks?", "spook"),
    (r"aliens?", "alien"),
    (r"shadow (?:person|people)", "shadow person"),
    (r"little (?:men|man)", "little man"),
    (r"little (?:people|beings)", "little people"),
    (r"ape[- ]?(?:like|man|men|woman)", "ape-like figure"),
    (r"humanoids?|human[- ]like (?:figures?|beings?)", "humanoid"),
];
static MATCHER: LazyLock<RegexSet> = LazyLock::new(|| {
    RegexSet::new(TERMS.iter().map(|(s, _)| format!(r"(?i)\b(?:{s})\b"))).unwrap()
});

pub fn label<'a>(description: &'a str, narrative: &str) -> (&'a str, &'static str) {
    let found = MATCHER.matches(description);
    let mut ids = found.iter();
    if let Some(i) = ids.next() {
        // A combined label is useful for works with two different figures.
        if ids.next().is_some() && description.contains(" and ") && i > 2 {
            return (description, "compound descriptor");
        }
        return (TERMS[i].1, "descriptor term");
    }
    // A personal name alone does not establish a new kind of apparition.
    // These three editorial codes already identify a particular form.
    match narrative {
        "spirit_person_narrative" => ("spirit", "reviewed narrative type"),
        "apparition_account" => ("apparition", "reviewed narrative type"),
        "ghost_legend" => ("ghost", "reviewed narrative type"),
        _ => (description, "reviewed descriptor"),
    }
}

// The original site classifies by source type, never by publisher address.
// Extend its seven families for the incoming media only.
pub fn source_family(kind: &str) -> Option<&'static str> {
    match kind {
        "historical_periodical" | "historic_press" | "digitised_book" => Some("repository"),
        "library_feature" | "radio_documentary" => Some("institutions"),
        "local_history_article"
        | "local_history_collection"
        | "authored_field_account"
        | "personal_diary"
        | "published_diary"
        | "published_interview"
        | "news_article"
        | "field_report"
        | "podcast_interview"
        | "podcast_show_notes"
        | "book_review"
        | "published_research_article"
        | "author_catalogue" => Some("modern_web"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn label_is_bound_to_description_or_reviewed_type() {
        assert_eq!(
            label("Fisher’s Ghost at a fence", "ghost_legend").0,
            "Fisher's Ghost"
        );
        assert_eq!(
            label("the figure of a child", "apparition_account").0,
            "apparition"
        );
        assert_eq!(label("a visitor", "encounter_account").0, "a visitor");
        assert_eq!(
            label("a witch and a vampire", "retelling_or_adaptation").0,
            "a witch and a vampire"
        );
        assert_eq!(label("a giant", "retelling_or_adaptation").0, "giant");
        assert_eq!(
            label("the Virgin of the Revelation", "apparition_account").0,
            "Virgin Mary"
        );
        assert_eq!(label("a little boy", "spirit_person_narrative").0, "spirit");
        assert_eq!(label("a hairy man", "encounter_account").0, "Hairy Man");
    }
}
