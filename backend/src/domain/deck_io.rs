//! Flashcard deck JSON / Excel import and export (port of the reference `flashcard-io.ts`).

use std::{collections::HashMap, io::Cursor};

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::bank_io::check_xlsx_zip_bounds;
use crate::{models::Flashcard, routes::questions::valid_image_url};

const FLASHCARD_HEADERS: [&str; 9] = [
    "id", "kanji", "hiragana", "text", "meaning", "note", "example", "tags", "imageUrl",
];
const METADATA_HEADERS: [&str; 4] = ["title", "description", "version", "subject"];

const MSG_FRONT: &str = "Mặt trước thẻ phải có nội dung";
const MSG_MEANING: &str = "Nghĩa của thẻ không được để trống";
const MSG_IMAGE: &str = "Link ảnh không hợp lệ. Vui lòng nhập đường dẫn tương đối bắt đầu bằng / hoặc URL http(s):// hợp lệ.";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CardFront {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kanji: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hiragana: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CardBack {
    #[serde(default)]
    pub meaning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

/// Card payload used by the card API and by the importers.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CardInput {
    pub front: CardFront,
    pub back: CardBack,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl CardInput {
    /// Trims everything and enforces: some front content, a non-empty meaning, a sane image URL.
    pub fn validate(mut self) -> Result<Self, String> {
        self.front.text = blank_to_none(self.front.text);
        self.front.kanji = blank_to_none(self.front.kanji);
        self.front.hiragana = blank_to_none(self.front.hiragana);
        self.front.image_url = blank_to_none(self.front.image_url);
        if let Some(url) = &self.front.image_url
            && !valid_image_url(url)
        {
            return Err(MSG_IMAGE.into());
        }
        let has_front = self.front.text.is_some()
            || self.front.kanji.is_some()
            || self.front.hiragana.is_some()
            || self.front.image_url.is_some();
        if !has_front {
            return Err(MSG_FRONT.into());
        }
        self.back.meaning = self.back.meaning.trim().to_string();
        if self.back.meaning.is_empty() {
            return Err(MSG_MEANING.into());
        }
        self.back.note = blank_to_none(self.back.note);
        self.back.example = blank_to_none(self.back.example);
        self.tags = self
            .tags
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        Ok(self)
    }
}

#[derive(Debug, Clone)]
pub struct ParsedDeck {
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub subject: Option<String>,
    pub cards: Vec<CardInput>,
}

// ---------- JSON ----------

fn invalid(path: &str, msg: &str) -> String {
    format!("Invalid flashcard deck JSON: {path}: {msg}")
}

fn text_or_number(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn opt_text(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_card_json(i: usize, v: &Value) -> Result<CardInput, String> {
    let path = format!("cards.{i}");
    let obj = v
        .as_object()
        .ok_or_else(|| invalid(&path, "Expected object"))?;
    let front = obj
        .get("front")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(&format!("{path}.front"), "Required"))?;
    let back = obj
        .get("back")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(&format!("{path}.back"), "Required"))?;
    let tags = match obj.get("tags") {
        Some(Value::Array(items)) => items.iter().filter_map(text_or_number).collect(),
        _ => Vec::new(),
    };
    CardInput {
        front: CardFront {
            text: opt_text(front, "text"),
            kanji: opt_text(front, "kanji"),
            hiragana: opt_text(front, "hiragana"),
            image_url: front
                .get("imageUrl")
                .and_then(Value::as_str)
                .map(str::to_string),
        },
        back: CardBack {
            meaning: back
                .get("meaning")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            note: opt_text(back, "note"),
            example: opt_text(back, "example"),
        },
        tags,
    }
    .validate()
    .map_err(|m| invalid(&path, &m))
}

/// Accepts a deck object or an array whose first element is the deck.
pub fn parse_deck_json(text: &str) -> Result<ParsedDeck, String> {
    let root: Value = serde_json::from_str(text).map_err(|_| "Invalid JSON format".to_string())?;
    let candidate = match &root {
        Value::Array(items) => items.first().cloned().unwrap_or(Value::Null),
        other => other.clone(),
    };
    let obj = candidate
        .as_object()
        .ok_or_else(|| "Invalid flashcard deck JSON: expected a deck object".to_string())?;
    let meta = obj
        .get("metadata")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("metadata", "Required"))?;
    let title = opt_text(meta, "title")
        .ok_or_else(|| invalid("metadata.title", "Tên bộ thẻ không được để trống"))?;
    if title.chars().count() > 200 {
        return Err(invalid("metadata.title", "Tối đa 200 ký tự"));
    }
    let raw_cards = obj
        .get("cards")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("cards", "Required"))?;
    if raw_cards.len() > 10_000 {
        return Err("File vượt quá giới hạn 10.000 mục.".into());
    }
    let cards = raw_cards
        .iter()
        .enumerate()
        .map(|(i, c)| parse_card_json(i, c))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ParsedDeck {
        title,
        description: opt_text(meta, "description"),
        version: meta
            .get("version")
            .and_then(text_or_number)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "1.0".into()),
        subject: opt_text(meta, "subject"),
        cards,
    })
}

// ---------- Excel ----------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Field {
    Id,
    Kanji,
    Text,
    Hiragana,
    Meaning,
    Note,
    Example,
    Tags,
    ImageUrl,
}

const HEADER_ALIASES: [(Field, &[&str]); 9] = [
    (Field::Id, &["id"]),
    (
        Field::Kanji,
        &[
            "kanji",
            "japanese",
            "term",
            "word",
            "front",
            "từ vựng",
            "question",
        ],
    ),
    (Field::Text, &["text", "nội dung"]),
    (
        Field::Hiragana,
        &[
            "hiragana",
            "reading",
            "kana",
            "furigana",
            "pronunciation",
            "phiên âm",
        ],
    ),
    (
        Field::Meaning,
        &[
            "meaning",
            "back",
            "vietnamese",
            "definition",
            "answer",
            "translation",
            "nghĩa",
        ],
    ),
    (Field::Note, &["note", "notes", "explanation", "ghi chú"]),
    (Field::Example, &["example", "examples", "ví dụ"]),
    (Field::Tags, &["tags", "tag", "chapter"]),
    (Field::ImageUrl, &["imageurl", "image_url", "image"]),
];

fn match_header_field(cell: &str) -> Option<Field> {
    let n = cell.trim().to_lowercase();
    HEADER_ALIASES
        .iter()
        .find(|(_, aliases)| aliases.contains(&n.as_str()))
        .map(|(f, _)| *f)
}

fn cell_text(cell: &Data) -> String {
    cell.to_string().trim().to_string()
}

/// Maps header cells to columns; `None` when the first row does not look like a header.
fn detect_header_mapping(first_row: &[String]) -> Option<HashMap<Field, usize>> {
    let mut mapping = HashMap::new();
    let mut matches = 0;
    for (col, cell) in first_row.iter().enumerate() {
        if cell.is_empty() {
            continue;
        }
        if let Some(f) = match_header_field(cell)
            && !mapping.contains_key(&f)
        {
            mapping.insert(f, col);
            matches += 1;
        }
    }
    let has_front = [Field::Kanji, Field::Text, Field::Hiragana]
        .iter()
        .any(|f| mapping.contains_key(f));
    let has_back = mapping.contains_key(&Field::Meaning);
    (matches >= 2 || (has_front && has_back)).then_some(mapping)
}

fn parse_tags_cell(raw: &str) -> Vec<String> {
    let sep = if raw.contains('|') { '|' } else { ',' };
    raw.split(sep)
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn non_empty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

pub fn parse_deck_xlsx(bytes: &[u8], title: &str) -> Result<ParsedDeck, String> {
    check_xlsx_zip_bounds(bytes)?;
    let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|_| "Invalid Excel file".to_string())?;
    let names = wb.sheet_names();
    if names.is_empty() {
        return Err("Excel file contains no worksheets".into());
    }
    let sheet = names
        .iter()
        .find(|n| n.eq_ignore_ascii_case("vocabulary"))
        .unwrap_or(&names[0])
        .clone();
    let (_, grid) = super::bank_io::read_sheet_bounded(&mut wb, &sheet, 10_000)?;

    let rows: Vec<Vec<String>> = grid
        .iter()
        .map(|r| r.iter().map(cell_text).collect::<Vec<_>>())
        .filter(|r| r.iter().any(|c| !c.is_empty()))
        .collect();
    if rows.is_empty() {
        return Err("Excel worksheet contains no flashcard rows".into());
    }

    let mapping = detect_header_mapping(&rows[0]);
    let start = usize::from(mapping.is_some());
    let mut cards = Vec::new();

    for (i, row) in rows.iter().enumerate().skip(start) {
        let at = |idx: usize| row.get(idx).cloned().unwrap_or_default();
        let card = if let Some(m) = &mapping {
            let get = |f: Field| m.get(&f).map(|c| at(*c)).unwrap_or_default();
            let (kanji, text, hiragana, image, meaning) = (
                get(Field::Kanji),
                get(Field::Text),
                get(Field::Hiragana),
                get(Field::ImageUrl),
                get(Field::Meaning),
            );
            if kanji.is_empty()
                && text.is_empty()
                && hiragana.is_empty()
                && image.is_empty()
                && meaning.is_empty()
            {
                continue;
            }
            if meaning.is_empty() {
                return Err(format!("Row {} is missing flashcard meaning", i + 1));
            }
            if kanji.is_empty() && text.is_empty() && hiragana.is_empty() && image.is_empty() {
                return Err(format!("Row {} is missing flashcard front content", i + 1));
            }
            CardInput {
                front: CardFront {
                    text: non_empty(text),
                    kanji: non_empty(kanji),
                    hiragana: non_empty(hiragana),
                    image_url: non_empty(image),
                },
                back: CardBack {
                    meaning,
                    note: non_empty(get(Field::Note)),
                    example: non_empty(get(Field::Example)),
                },
                tags: parse_tags_cell(&get(Field::Tags)),
            }
        } else {
            let (c0, c1, c2, c3) = (at(0), at(1), at(2), at(3));
            if c0.is_empty() && c1.is_empty() && c2.is_empty() {
                continue;
            }
            let three = !c2.is_empty();
            let meaning = if three { c2 } else { c1.clone() };
            if meaning.is_empty() {
                return Err(format!("Row {} is missing flashcard meaning", i + 1));
            }
            let front = if three {
                CardFront {
                    kanji: non_empty(c0),
                    hiragana: non_empty(c1),
                    ..Default::default()
                }
            } else {
                CardFront {
                    text: non_empty(c0),
                    ..Default::default()
                }
            };
            if front.kanji.is_none() && front.hiragana.is_none() && front.text.is_none() {
                return Err(format!("Row {} is missing flashcard front content", i + 1));
            }
            CardInput {
                front,
                back: CardBack {
                    meaning,
                    note: if three { non_empty(c3) } else { None },
                    example: None,
                },
                tags: Vec::new(),
            }
        };
        cards.push(
            card.validate()
                .map_err(|m| format!("Invalid flashcard Excel data: row {}: {m}", i + 1))?,
        );
    }
    if cards.is_empty() {
        return Err("No valid flashcards found in Excel file".into());
    }

    let meta: HashMap<String, String> =
        match names.iter().find(|n| n.eq_ignore_ascii_case("metadata")) {
            Some(n) => {
                let (_, r) = super::bank_io::read_sheet_bounded(
                    &mut wb,
                    &n.clone(),
                    super::bank_io::MAX_META_ROWS,
                )?;
                let mut it = r.iter();
                let headers: Vec<String> = it
                    .next()
                    .map(|h| h.iter().map(|c| cell_text(c).to_lowercase()).collect())
                    .unwrap_or_default();
                match it.next() {
                    Some(row) => headers
                        .into_iter()
                        .zip(row.iter().map(cell_text))
                        .filter(|(k, _)| !k.is_empty())
                        .collect(),
                    None => HashMap::new(),
                }
            }
            None => HashMap::new(),
        };
    let pick = |k: &str| meta.get(k).filter(|v| !v.is_empty()).cloned();
    Ok(ParsedDeck {
        title: pick("title")
            .or_else(|| non_empty(title.trim().to_string()))
            .unwrap_or_else(|| "Flashcards".into()),
        description: pick("description"),
        version: pick("version").unwrap_or_else(|| "1.0".into()),
        subject: pick("subject"),
        cards,
    })
}

// ---------- export ----------

pub struct DeckExport<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub version: &'a str,
    pub subject: Option<&'a str>,
    pub cards: &'a [Flashcard],
}

fn card_front(card: &Flashcard) -> CardFront {
    serde_json::from_value(card.front.clone()).unwrap_or_default()
}

fn card_back(card: &Flashcard) -> CardBack {
    serde_json::from_value(card.back.clone()).unwrap_or_default()
}

pub fn export_deck_json(deck: &DeckExport) -> String {
    let mut metadata = Map::new();
    metadata.insert("title".into(), json!(deck.title));
    if let Some(d) = deck.description {
        metadata.insert("description".into(), json!(d));
    }
    metadata.insert("version".into(), json!(deck.version));
    if let Some(s) = deck.subject {
        metadata.insert("subject".into(), json!(s));
    }
    let cards: Vec<Value> = deck
        .cards
        .iter()
        .map(|c| {
            let f = card_front(c);
            let b = card_back(c);
            let mut front = Map::new();
            for (k, v) in [
                ("text", f.text),
                ("kanji", f.kanji),
                ("hiragana", f.hiragana),
                ("imageUrl", f.image_url),
            ] {
                if let Some(v) = v {
                    front.insert(k.into(), json!(v));
                }
            }
            let mut back = Map::new();
            back.insert("meaning".into(), json!(b.meaning));
            if let Some(n) = b.note {
                back.insert("note".into(), json!(n));
            }
            if let Some(e) = b.example {
                back.insert("example".into(), json!(e));
            }
            let mut card = Map::new();
            card.insert("id".into(), json!(c.id));
            card.insert("front".into(), Value::Object(front));
            card.insert("back".into(), Value::Object(back));
            if !c.tags.is_empty() {
                card.insert("tags".into(), json!(c.tags));
            }
            Value::Object(card)
        })
        .collect();
    serde_json::to_string_pretty(&json!({"metadata": metadata, "cards": cards})).unwrap_or_default()
}

pub fn export_deck_xlsx(deck: &DeckExport) -> Vec<u8> {
    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        ws.set_name("Vocabulary").expect("static sheet name");
        for (c, h) in FLASHCARD_HEADERS.iter().enumerate() {
            ws.write_string(0, c as u16, *h).expect("header cell");
        }
        for (i, card) in deck.cards.iter().enumerate() {
            let (f, b) = (card_front(card), card_back(card));
            let cells = [
                card.id.to_string(),
                f.kanji.unwrap_or_default(),
                f.hiragana.unwrap_or_default(),
                f.text.unwrap_or_default(),
                b.meaning,
                b.note.unwrap_or_default(),
                b.example.unwrap_or_default(),
                card.tags.join(" | "),
                f.image_url.unwrap_or_default(),
            ];
            for (c, v) in cells.iter().enumerate() {
                ws.write_string((i + 1) as u32, c as u16, super::bank_io::clip_cell(v))
                    .expect("data cell");
            }
        }
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name("Metadata").expect("static sheet name");
        for (c, h) in METADATA_HEADERS.iter().enumerate() {
            ws.write_string(0, c as u16, *h).expect("header cell");
        }
        let cells = [
            deck.title,
            deck.description.unwrap_or_default(),
            deck.version,
            deck.subject.unwrap_or_default(),
        ];
        for (c, v) in cells.iter().enumerate() {
            ws.write_string(1, c as u16, super::bank_io::clip_cell(v))
                .expect("meta cell");
        }
    }
    wb.save_to_buffer().expect("xlsx serialisation")
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn xlsx_with(sheets: &[(&str, Vec<Vec<&str>>)]) -> Vec<u8> {
        let mut wb = Workbook::new();
        for (name, rows) in sheets {
            let ws = wb.add_worksheet();
            ws.set_name(*name).unwrap();
            for (r, row) in rows.iter().enumerate() {
                for (c, v) in row.iter().enumerate() {
                    ws.write_string(r as u32, c as u16, *v).unwrap();
                }
            }
        }
        wb.save_to_buffer().unwrap()
    }

    fn cards() -> Vec<Flashcard> {
        vec![
            Flashcard {
                id: Uuid::new_v4(),
                front: json!({"kanji": "水", "hiragana": "みず", "text": "Water", "image_url": "https://example.com/water.png"}),
                back: json!({"meaning": "Nước", "note": "Kanji N5", "example": "水を飲みます。"}),
                tags: vec!["N5".into(), "Nature".into()],
                position: 0,
            },
            Flashcard {
                id: Uuid::new_v4(),
                front: json!({"kanji": "山", "hiragana": "やま"}),
                back: json!({"meaning": "Núi"}),
                tags: vec![],
                position: 1,
            },
        ]
    }

    fn export<'a>(cards: &'a [Flashcard]) -> DeckExport<'a> {
        DeckExport {
            title: "JLPT N5 Vocabulary",
            description: Some("Core beginner words"),
            version: "1.2",
            subject: Some("Japanese"),
            cards,
        }
    }

    #[test]
    fn export_xlsx_survives_oversized_cells() {
        let big = "x".repeat(40_000);
        let cards = vec![Flashcard {
            id: Uuid::new_v4(),
            front: json!({"kanji": big}),
            back: json!({"meaning": big}),
            tags: vec![],
            position: 0,
        }];
        let mut e = export(&cards);
        e.description = Some(&big);
        assert!(!export_deck_xlsx(&e).is_empty());
    }

    #[test]
    fn json_rejects_too_many_cards_and_long_title() {
        let cards = vec![json!({"front": {"text": "a"}, "back": {"meaning": "b"}}); 10_001];
        let j = json!({"metadata": {"title": "t"}, "cards": cards}).to_string();
        assert!(parse_deck_json(&j).unwrap_err().contains("10.000"));
        let j = json!({"metadata": {"title": "t".repeat(201)}, "cards": []}).to_string();
        assert!(parse_deck_json(&j).is_err());
    }

    fn assert_same_cards(parsed: &[CardInput], original: &[Flashcard]) {
        assert_eq!(parsed.len(), original.len());
        for (p, o) in parsed.iter().zip(original) {
            assert_eq!(p.front, card_front(o));
            assert_eq!(p.back, card_back(o));
            assert_eq!(p.tags, o.tags);
        }
    }

    #[test]
    fn json_round_trip() {
        let cs = cards();
        let parsed = parse_deck_json(&export_deck_json(&export(&cs))).unwrap();
        assert_eq!(parsed.title, "JLPT N5 Vocabulary");
        assert_eq!(parsed.description.as_deref(), Some("Core beginner words"));
        assert_eq!(parsed.version, "1.2");
        assert_eq!(parsed.subject.as_deref(), Some("Japanese"));
        assert_same_cards(&parsed.cards, &cs);
    }

    #[test]
    fn json_array_of_decks_uses_the_first() {
        let parsed = parse_deck_json(
            r#"[{"metadata":{"title":"Array Deck","version":"1.0"},
                 "cards":[{"id":"","front":{"text":"Hello"},"back":{"meaning":"Xin chào"}}]}]"#,
        )
        .unwrap();
        assert_eq!(parsed.title, "Array Deck");
        assert_eq!(parsed.cards.len(), 1);
        assert_eq!(parsed.cards[0].front.text.as_deref(), Some("Hello"));
    }

    #[test]
    fn json_errors_are_clear() {
        assert_eq!(
            parse_deck_json("{not-json").unwrap_err(),
            "Invalid JSON format"
        );
        assert!(
            parse_deck_json("\"just a string\"")
                .unwrap_err()
                .contains("Invalid flashcard deck JSON")
        );
        let empty_front = r#"{"metadata":{"title":"Bad","version":"1.0"},"cards":[{"id":"1","front":{},"back":{"meaning":"test"}}]}"#;
        let err = parse_deck_json(empty_front).unwrap_err();
        assert!(
            err.contains("Invalid flashcard deck JSON") && err.contains(MSG_FRONT),
            "{err}"
        );
    }

    #[test]
    fn xlsx_round_trip() {
        let cs = cards();
        let parsed = parse_deck_xlsx(&export_deck_xlsx(&export(&cs)), "Fallback Title").unwrap();
        assert_eq!(parsed.title, "JLPT N5 Vocabulary");
        assert_eq!(parsed.description.as_deref(), Some("Core beginner words"));
        assert_eq!(parsed.version, "1.2");
        assert_eq!(parsed.subject.as_deref(), Some("Japanese"));
        assert_same_cards(&parsed.cards, &cs);
    }

    #[test]
    fn xlsx_positional_three_columns() {
        let bytes = xlsx_with(&[(
            "Vocabulary",
            vec![
                vec!["食べる", "たべる", "Ăn", "Động từ nhóm 2"],
                vec!["本", "ほん", "Sách"],
            ],
        )]);
        let parsed = parse_deck_xlsx(&bytes, "Positional N5").unwrap();
        assert_eq!(parsed.title, "Positional N5");
        assert_eq!(parsed.version, "1.0");
        assert_eq!(parsed.cards.len(), 2);
        assert_eq!(parsed.cards[0].front.kanji.as_deref(), Some("食べる"));
        assert_eq!(parsed.cards[0].front.hiragana.as_deref(), Some("たべる"));
        assert_eq!(parsed.cards[0].back.meaning, "Ăn");
        assert_eq!(parsed.cards[0].back.note.as_deref(), Some("Động từ nhóm 2"));
        assert_eq!(parsed.cards[1].back.note, None);
    }

    #[test]
    fn xlsx_header_aliases_and_two_column_positional() {
        let aliased = xlsx_with(&[(
            "Sheet1",
            vec![
                vec!["Từ vựng", "Reading", "Nghĩa", "Tags"],
                vec!["情報", "じょうほう", "thông tin", "IT, Basic"],
            ],
        )]);
        let parsed = parse_deck_xlsx(&aliased, "T").unwrap();
        assert_eq!(parsed.cards[0].front.kanji.as_deref(), Some("情報"));
        assert_eq!(
            parsed.cards[0].front.hiragana.as_deref(),
            Some("じょうほう")
        );
        assert_eq!(parsed.cards[0].tags, vec!["IT", "Basic"]);

        let two = xlsx_with(&[("Sheet1", vec![vec!["Hello", "Xin chào"]])]);
        let parsed = parse_deck_xlsx(&two, "T").unwrap();
        assert_eq!(parsed.cards[0].front.text.as_deref(), Some("Hello"));
        assert_eq!(parsed.cards[0].back.meaning, "Xin chào");
    }

    #[test]
    fn xlsx_oversized_sheet_is_rejected_without_allocating() {
        for (row, col) in [(0u32, 100u16), (15_000, 0)] {
            let mut wb = Workbook::new();
            let ws = wb.add_worksheet();
            ws.write_string(0, 0, "question").unwrap();
            ws.write_string(row, col, "x").unwrap();
            let bytes = wb.save_to_buffer().unwrap();
            let started = std::time::Instant::now();
            assert!(
                parse_deck_xlsx(&bytes, "T")
                    .unwrap_err()
                    .contains("too large")
            );
            assert!(started.elapsed().as_secs() < 2);
        }
    }

    #[test]
    fn xlsx_missing_meaning_and_empty_sheet_errors() {
        let missing = xlsx_with(&[(
            "Vocabulary",
            vec![vec!["kanji", "meaning"], vec!["水", "Nước"], vec!["山", ""]],
        )]);
        assert_eq!(
            parse_deck_xlsx(&missing, "T").unwrap_err(),
            "Row 3 is missing flashcard meaning"
        );
        let empty = xlsx_with(&[("Vocabulary", vec![])]);
        assert_eq!(
            parse_deck_xlsx(&empty, "T").unwrap_err(),
            "Excel worksheet contains no flashcard rows"
        );
        assert_eq!(
            parse_deck_xlsx(b"nope", "T").unwrap_err(),
            "Invalid Excel file"
        );
    }

    #[test]
    fn card_validation_messages() {
        let ok = CardInput {
            front: CardFront {
                text: Some(" hi ".into()),
                ..Default::default()
            },
            back: CardBack {
                meaning: " yo ".into(),
                ..Default::default()
            },
            tags: vec![" a ".into(), "".into()],
        };
        let v = ok.clone().validate().unwrap();
        assert_eq!(
            (v.front.text.as_deref(), v.back.meaning.as_str()),
            (Some("hi"), "yo")
        );
        assert_eq!(v.tags, vec!["a"]);
        let mut no_front = ok.clone();
        no_front.front.text = Some("  ".into());
        assert_eq!(no_front.validate().unwrap_err(), MSG_FRONT);
        let mut no_meaning = ok;
        no_meaning.back.meaning = " ".into();
        assert_eq!(no_meaning.validate().unwrap_err(), MSG_MEANING);
    }
}
