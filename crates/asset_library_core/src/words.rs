//! Splitting names such as `BrickWall_02` into the words that people search for.

use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Lower,
    Upper,
    Digit,
    Other,
}

fn sort(letter: char) -> Sort {
    if letter.is_numeric() {
        Sort::Digit
    } else if letter.is_uppercase() {
        Sort::Upper
    } else if letter.is_alphabetic() {
        Sort::Lower
    } else {
        Sort::Other
    }
}

/// Where the words of a name are: "HDRIMap_2k" is HDRI, Map, 2, k.
pub fn places(name: &str) -> Vec<Range<usize>> {
    let letters: Vec<(usize, char)> = name.char_indices().collect();
    let mut words: Vec<Range<usize>> = Vec::new();
    for (index, &(at, letter)) in letters.iter().enumerate() {
        let own = sort(letter);
        let before = index.checked_sub(1).map_or(Sort::Other, |at| sort(letters[at].1));
        let after = letters.get(index + 1).map_or(Sort::Other, |&(_, next)| sort(next));
        let starts = match (before, own) {
            (Sort::Upper, Sort::Lower) => false,
            // The M of "HDRIMap".
            (Sort::Upper, Sort::Upper) => after == Sort::Lower,
            (before, own) => before != own,
        };
        let end = at + letter.len_utf8();
        match words.last_mut() {
            _ if own == Sort::Other => {}
            Some(word) if !starts => word.end = end,
            _ => words.push(at..end),
        }
    }
    words
}

/// The words of a name in lower case.
pub fn split(name: &str) -> Vec<String> {
    places(name).into_iter().map(|place| name[place].to_lowercase()).collect()
}

/// What goes into the search index: the name as it is, and its words.
pub fn searchable(name: &str) -> String {
    format!("{name} {}", split(name).join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fall_into_words() {
        assert_eq!(split("BrickWall_02"), ["brick", "wall", "02"]);
        assert_eq!(split("HDRIMap-2kWall"), ["hdri", "map", "2", "k", "wall"]);
        assert_eq!(split("Türe.alt"), ["türe", "alt"]);
        assert!(split("__").is_empty());
    }
}
