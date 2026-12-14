use serde::{Deserialize, Serialize};

use crate::normalize_name;

pub const INGREDIENT_TAXONOMY_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngredientTerm {
    AddedSugar,
    PalmOil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngredientPresence {
    Listed,
    NotListed,
    Ambiguous,
    Incomplete,
}

// Entries are exact aliases after whitespace and case normalization. Unknown compound terms
// can hide either ingredient. Extend this list only alongside the taxonomy version.
const SUGARS: &[&str] = &[
    "sugar",
    "added sugar",
    "cane sugar",
    "brown sugar",
    "raw cane sugar",
    "sucrose",
    "glucose",
    "dextrose",
    "fructose",
    "glucose syrup",
    "invert sugar",
    "invert sugar syrup",
    "honey",
    "gur",
    "jaggery",
    "palm sugar",
    "molasses",
];
const PALM_OILS: &[&str] = &[
    "palm oil",
    "refined palm oil",
    "refined palmolein",
    "palm olein",
    "palmolein",
    "palm stearin",
    "red palm oil",
];
const OTHER: &[&str] = &[
    "peanuts",
    "roasted peanuts",
    "groundnuts",
    "roasted groundnuts",
    "salt",
    "sea salt",
    "rock salt",
    "water",
    "cocoa",
    "cocoa powder",
    "oats",
    "rolled oats",
    "whey protein isolate",
    "whey protein concentrate",
    "soy protein isolate",
    "pea protein isolate",
    "sunflower oil",
    "peanut oil",
    "groundnut oil",
    "coconut oil",
    "canola oil",
    "rice bran oil",
];

pub fn listed_ingredient(
    term: IngredientTerm,
    declaration: &[String],
    complete: bool,
) -> IngredientPresence {
    let relevant = match term {
        IngredientTerm::AddedSugar => SUGARS,
        IngredientTerm::PalmOil => PALM_OILS,
    };
    let mut ambiguous = false;
    for raw in declaration {
        let ingredient = normalize_name(raw);
        let ingredient = ingredient.as_str();
        if relevant.contains(&ingredient) {
            return IngredientPresence::Listed;
        }
        if !(SUGARS.contains(&ingredient)
            || PALM_OILS.contains(&ingredient)
            || OTHER.contains(&ingredient))
        {
            ambiguous = true;
        }
    }
    if !complete || declaration.is_empty() {
        IngredientPresence::Incomplete
    } else if ambiguous {
        IngredientPresence::Ambiguous
    } else {
        IngredientPresence::NotListed
    }
}
