//! Bank JSON / Excel import and export (port of the reference `lib/export` and bank validation).

use std::{collections::HashMap, io::Cursor};

use calamine::{Data, DataRef, Reader, Xlsx, open_workbook_from_rs};
use rust_xlsxwriter::Workbook;
use serde_json::{Map, Value, json};

use crate::{
    models::{BankDetail, ExamRule},
    routes::questions::QuestionInput,
};

const QUESTION_HEADERS: [&str; 9] = [
    "id",
    "type",
    "difficulty",
    "chapter",
    "question",
    "imageUrl",
    "choices",
    "answer",
    "explanation",
];
/// Excel's per-cell limit; longer text would make `write_string` fail.
const MAX_CELL_CHARS: usize = 32_767;

/// Truncates to Excel's cell limit on a char boundary.
pub(crate) fn clip_cell(s: &str) -> &str {
    s.char_indices()
        .nth(MAX_CELL_CHARS)
        .map_or(s, |(i, _)| &s[..i])
}

const MAX_SHEET_ROWS: u32 = 10_000;
const MAX_SHEET_COLS: u32 = 64;
const MAX_SHEET_CELLS: usize = 200_000;
pub(crate) const MAX_META_ROWS: u32 = 100;

const MAX_ZIP_ENTRIES: usize = 200;
const MAX_ZIP_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ZIP_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SHEET_TEXT_BYTES: usize = 16 * 1024 * 1024;

/// Rejects zip bombs from the central directory alone, before anything is inflated.
pub(crate) fn check_xlsx_zip_bounds(bytes: &[u8]) -> Result<(), String> {
    let too_big = || "Excel file exceeds maximum uncompressed size limit".to_string();
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid Excel file".to_string())?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(too_big());
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let size = archive
            .by_index_raw(i)
            .map_err(|_| "Invalid Excel file".to_string())?
            .size();
        total = total.saturating_add(size);
        if size > MAX_ZIP_ENTRY_BYTES || total > MAX_ZIP_TOTAL_BYTES {
            return Err(too_big());
        }
    }
    Ok(())
}

/// Streams a worksheet into a compact grid, rejecting oversized sheets
/// before any sparse allocation (`worksheet_range` would fill the whole bounding box).
/// Returns the absolute 0-based first row and the dense rows from there.
pub(crate) fn read_sheet_bounded<RS: std::io::Read + std::io::Seek>(
    wb: &mut Xlsx<RS>,
    name: &str,
    max_rows: u32,
) -> Result<(usize, Vec<Vec<Data>>), String> {
    let too_big =
        || format!("Excel worksheet is too large (max {max_rows} rows x {MAX_SHEET_COLS} columns)");
    let mut reader = wb
        .worksheet_cells_reader(name)
        .map_err(|_| "Missing worksheet in Excel file".to_string())?;
    let mut cells: Vec<(u32, u32, Data)> = Vec::new();
    let mut seen = 0usize;
    let mut text_bytes = 0usize;
    while let Some(cell) = reader
        .next_cell()
        .map_err(|_| "Invalid Excel file".to_string())?
    {
        let (r, c) = cell.get_position();
        seen += 1;
        if r >= max_rows || c >= MAX_SHEET_COLS || seen > MAX_SHEET_CELLS {
            return Err(too_big());
        }
        let text_len = match cell.get_value() {
            DataRef::String(s) => Some((s.len(), s.chars().count())),
            DataRef::SharedString(s) => Some((s.len(), s.chars().count())),
            _ => None,
        };
        if let Some((len, chars)) = text_len {
            if chars > MAX_CELL_CHARS {
                return Err("Excel cell exceeds maximum length".into());
            }
            text_bytes += len;
            if text_bytes > MAX_SHEET_TEXT_BYTES {
                return Err(too_big());
            }
        }
        let value = Data::from(cell.get_value().clone());
        if !matches!(value, Data::Empty) {
            cells.push((r, c, value));
        }
    }
    let (Some(r0), Some(r1), Some(c0), Some(c1)) = (
        cells.iter().map(|c| c.0).min(),
        cells.iter().map(|c| c.0).max(),
        cells.iter().map(|c| c.1).min(),
        cells.iter().map(|c| c.1).max(),
    ) else {
        return Ok((0, Vec::new()));
    };
    let width = (c1 - c0 + 1) as usize;
    let mut rows = vec![vec![Data::Empty; width]; (r1 - r0 + 1) as usize];
    for (r, c, v) in cells {
        rows[(r - r0) as usize][(c - c0) as usize] = v;
    }
    Ok((r0 as usize, rows))
}

const METADATA_HEADERS: [&str; 4] = ["subject", "bankName", "version", "author"];

#[derive(Debug, Clone)]
pub struct ParsedMeta {
    pub subject: String,
    pub bank_name: Option<String>,
    pub version: String,
    pub author: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TemplateInput {
    pub name: String,
    pub description: Option<String>,
    pub mode: String,
    pub time_limit_seconds: Option<i32>,
    pub shuffle_questions: bool,
    pub shuffle_answers: bool,
    pub rules: Vec<ExamRule>,
}

#[derive(Debug, Clone)]
pub struct ParsedBank {
    pub metadata: ParsedMeta,
    pub templates: Vec<TemplateInput>,
    pub questions: Vec<QuestionInput>,
}

/// The three templates every bank without templates receives.
pub fn default_templates() -> Vec<TemplateInput> {
    [
        (
            "Luyện tập nhanh (10 câu)",
            "Lấy ngẫu nhiên 10 câu hỏi từ ngân hàng",
            10,
        ),
        (
            "Luyện tập tiêu chuẩn (20 câu)",
            "Lấy ngẫu nhiên 20 câu hỏi từ ngân hàng",
            20,
        ),
        (
            "Luyện tập toàn bộ",
            "Ôn tập tất cả câu hỏi có trong ngân hàng",
            9999,
        ),
    ]
    .into_iter()
    .map(|(name, description, count)| TemplateInput {
        name: name.into(),
        description: Some(description.into()),
        mode: "practice".into(),
        time_limit_seconds: None,
        shuffle_questions: true,
        shuffle_answers: true,
        rules: vec![ExamRule {
            r#type: "default".into(),
            count,
            chapter: None,
            difficulty: None,
        }],
    })
    .collect()
}

/// choices present → `multiple` for an array answer, else `single`; no choices → `fill_in_blank`.
///
/// A question without choices whose declared `type` mentions "choice" (a choice question with its
/// options lost, e.g. by OCR) stays a choice question instead of becoming a typed answer.
pub fn infer_question_type(
    choices: Option<&Vec<String>>,
    answer: &Value,
    declared_type: Option<&str>,
) -> &'static str {
    let has_choices = choices.is_some_and(|c| !c.is_empty());
    let declared_choice = declared_type.is_some_and(|t| t.to_lowercase().contains("choice"));
    if has_choices || declared_choice {
        if answer.is_array() {
            "multiple"
        } else {
            "single"
        }
    } else {
        "fill_in_blank"
    }
}

// ---------- JSON import ----------

fn invalid(path: &str, msg: &str) -> String {
    format!("Invalid question bank JSON: {path}: {msg}")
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

fn parse_answer(v: Option<&Value>, path: &str) -> Result<Value, String> {
    match v {
        Some(Value::String(s)) => Ok(Value::String(s.clone())),
        Some(Value::Number(n)) => Ok(Value::String(n.to_string())),
        Some(Value::Array(items)) => {
            let strings: Option<Vec<String>> = items.iter().map(text_or_number).collect();
            strings
                .map(|s| json!(s))
                .ok_or_else(|| invalid(path, "Invalid input"))
        }
        _ => Err(invalid(path, "Required")),
    }
}

fn parse_question_json(i: usize, v: &Value) -> Result<QuestionInput, String> {
    let path = format!("questions.{i}");
    let obj = v
        .as_object()
        .ok_or_else(|| invalid(&path, "Expected object"))?;
    let question = obj
        .get("question")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(&format!("{path}.question"), "Required"))?
        .to_string();
    let choices = match obj.get("choices") {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => Some(
            items
                .iter()
                .map(text_or_number)
                .collect::<Option<Vec<String>>>()
                .ok_or_else(|| invalid(&format!("{path}.choices"), "Invalid input"))?,
        ),
        Some(_) => return Err(invalid(&format!("{path}.choices"), "Expected array")),
    };
    let answer = parse_answer(obj.get("answer"), &format!("{path}.answer"))?;
    let question_type = match obj.get("questionType").and_then(Value::as_str) {
        Some(t @ ("single" | "multiple" | "fill_in_blank")) => t.to_string(),
        Some(_) => return Err(invalid(&format!("{path}.questionType"), "Invalid option")),
        None => infer_question_type(choices.as_ref(), &answer, opt_text(obj, "type").as_deref())
            .to_string(),
    };
    QuestionInput {
        r#type: opt_text(obj, "type"),
        question_type,
        difficulty: obj.get("difficulty").and_then(text_or_number),
        chapter: opt_text(obj, "chapter"),
        question,
        image_url: obj
            .get("imageUrl")
            .and_then(Value::as_str)
            .map(str::to_string),
        choices,
        answer,
        explanation: opt_text(obj, "explanation"),
    }
    .validate_lenient()
    .map_err(|e| invalid(&path, &e.to_string()))
}

fn parse_template_json(i: usize, v: &Value) -> Result<TemplateInput, String> {
    let path = format!("examTemplates.{i}");
    let obj = v
        .as_object()
        .ok_or_else(|| invalid(&path, "Expected object"))?;
    let name = opt_text(obj, "name").ok_or_else(|| invalid(&format!("{path}.name"), "Required"))?;
    if name.chars().count() > 120 {
        return Err(invalid(&format!("{path}.name"), "Tối đa 120 ký tự"));
    }
    let mode = match obj.get("mode").and_then(Value::as_str) {
        None => "practice".to_string(),
        Some(m @ ("practice" | "exam")) => m.to_string(),
        Some(_) => return Err(invalid(&format!("{path}.mode"), "Invalid option")),
    };
    let time_limit_seconds = match obj.get("timeLimitSeconds") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_i64().filter(|n| *n > 0 && *n <= i64::from(i32::MAX)) {
            Some(n) => Some(n as i32),
            None => {
                return Err(invalid(
                    &format!("{path}.timeLimitSeconds"),
                    "Invalid input",
                ));
            }
        },
    };
    let mut rules = Vec::new();
    if let Some(Value::Array(items)) = obj.get("rules") {
        if items.len() > 50 {
            return Err(invalid(&format!("{path}.rules"), "Tối đa 50 quy tắc"));
        }
        for (j, r) in items.iter().enumerate() {
            let rp = format!("{path}.rules.{j}");
            let ro = r
                .as_object()
                .ok_or_else(|| invalid(&rp, "Expected object"))?;
            let count = ro
                .get("count")
                .and_then(Value::as_f64)
                .filter(|c| *c > 0.0)
                .ok_or_else(|| invalid(&format!("{rp}.count"), "Number must be greater than 0"))?;
            rules.push(ExamRule {
                r#type: opt_text(ro, "type").unwrap_or_else(|| "default".into()),
                count: count.ceil() as i64,
                chapter: opt_text(ro, "chapter"),
                difficulty: ro
                    .get("difficulty")
                    .and_then(text_or_number)
                    .map(|d| d.trim().to_string())
                    .filter(|d| !d.is_empty()),
            });
        }
    }
    if rules.is_empty() {
        // a template without rules could never generate a session
        rules.push(ExamRule {
            r#type: "default".into(),
            count: 9999,
            chapter: None,
            difficulty: None,
        });
    }
    Ok(TemplateInput {
        name,
        description: opt_text(obj, "description"),
        mode,
        time_limit_seconds,
        shuffle_questions: obj
            .get("shuffleQuestions")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        shuffle_answers: obj
            .get("shuffleAnswers")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        rules,
    })
}

pub fn parse_bank_json(text: &str) -> Result<ParsedBank, String> {
    let root: Value = serde_json::from_str(text).map_err(|_| "Invalid JSON format".to_string())?;
    let obj = root
        .as_object()
        .ok_or_else(|| invalid("root", "Expected object, received array or scalar"))?;
    let meta = obj
        .get("metadata")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("metadata", "Required"))?;
    let subject = opt_text(meta, "subject")
        .ok_or_else(|| invalid("metadata.subject", "Tên môn học không được để trống"))?;
    let bank_name = opt_text(meta, "bankName");
    if bank_name
        .as_deref()
        .is_some_and(|n| n.chars().count() > 200)
    {
        return Err(invalid("metadata.bankName", "Tối đa 200 ký tự"));
    }
    let metadata = ParsedMeta {
        subject,
        bank_name,
        version: meta
            .get("version")
            .and_then(text_or_number)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "1.0".into()),
        author: opt_text(meta, "author"),
    };
    let raw_questions = obj
        .get("questions")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("questions", "Required"))?;
    if raw_questions.len() > 10_000 {
        return Err("File vượt quá giới hạn 10.000 mục.".into());
    }
    let questions = raw_questions
        .iter()
        .enumerate()
        .map(|(i, q)| parse_question_json(i, q))
        .collect::<Result<Vec<_>, _>>()?;
    let mut templates = match obj.get("examTemplates") {
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(i, t)| parse_template_json(i, t))
            .collect::<Result<Vec<_>, _>>()?,
        _ => Vec::new(),
    };
    if templates.is_empty() {
        templates = default_templates();
    }
    Ok(ParsedBank {
        metadata,
        templates,
        questions,
    })
}

// ---------- Excel import ----------

fn cell_text(cell: &Data) -> String {
    cell.to_string().trim().to_string()
}

fn parse_json_string_array(raw: &str) -> Option<Vec<String>> {
    if !(raw.starts_with('[') && raw.ends_with(']')) {
        return None;
    }
    let parsed: Vec<Value> = serde_json::from_str(raw).ok()?;
    parsed.iter().map(text_or_number).collect()
}

fn parse_choices_cell(raw: &str) -> Option<Vec<String>> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(arr) = parse_json_string_array(raw) {
        return (!arr.is_empty()).then_some(arr);
    }
    let sep = if raw.contains('|') {
        '|'
    } else if raw.contains('\n') {
        '\n'
    } else {
        return Some(vec![raw.to_string()]);
    };
    let items: Vec<String> = raw
        .split(sep)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    (!items.is_empty()).then_some(items)
}

fn parse_answer_cell(raw: &str, choices: Option<&Vec<String>>) -> Value {
    let raw = raw.trim();
    if raw.is_empty() {
        return Value::String(String::new());
    }
    if let Some(arr) = parse_json_string_array(raw) {
        return json!(arr);
    }
    let list: &[String] = choices.map(Vec::as_slice).unwrap_or(&[]);
    if list.iter().any(|c| c == raw) {
        return Value::String(raw.to_string());
    }
    if raw.contains('|') {
        let parts: Vec<String> = raw
            .split('|')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() > 1 {
            let matched = parts.iter().filter(|p| list.contains(p)).count();
            if matched >= 2 || (!list.is_empty() && matched == parts.len()) {
                return json!(parts);
            }
        }
    }
    Value::String(raw.to_string())
}

/// Lower-cased header → cell text, first occurrence wins.
fn normalize_row(headers: &[String], row: &[Data]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for (key, cell) in headers.iter().zip(row) {
        if !key.is_empty() {
            map.entry(key.clone()).or_insert_with(|| cell_text(cell));
        }
    }
    map
}

fn header_keys(row: &[Data]) -> Vec<String> {
    row.iter().map(|c| cell_text(c).to_lowercase()).collect()
}

pub fn parse_bank_xlsx(
    bytes: &[u8],
    fallback_subject: &str,
    fallback_name: Option<&str>,
) -> Result<ParsedBank, String> {
    check_xlsx_zip_bounds(bytes)?;
    let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|_| "Invalid Excel file".to_string())?;
    let names = wb.sheet_names();
    if names.is_empty() {
        return Err("Excel file contains no worksheets".into());
    }
    let explicit = names.iter().find(|n| n.eq_ignore_ascii_case("questions"));
    let sheet_name = explicit.unwrap_or(&names[0]).clone();
    let (start_row, grid) = read_sheet_bounded(&mut wb, &sheet_name, MAX_SHEET_ROWS)?;
    let mut rows = grid.iter().map(Vec::as_slice);
    let headers = rows.next().map(header_keys).unwrap_or_default();
    let data_rows: Vec<&[Data]> = rows.collect();

    if explicit.is_none() && !data_rows.is_empty() && !headers.iter().any(|h| h == "question") {
        return Err("Missing \"Questions\" worksheet or \"question\" column in Excel file".into());
    }

    let meta_name = names.iter().find(|n| n.eq_ignore_ascii_case("metadata"));
    let meta_row: HashMap<String, String> = match meta_name {
        Some(n) => {
            let (_, r) = read_sheet_bounded(&mut wb, &n.clone(), MAX_META_ROWS)?;
            let mut it = r.iter().map(Vec::as_slice);
            let h = it.next().map(header_keys).unwrap_or_default();
            it.next()
                .map(|row| normalize_row(&h, row))
                .unwrap_or_default()
        }
        None => HashMap::new(),
    };
    let non_blank = |k: &str| meta_row.get(k).filter(|v| !v.is_empty()).cloned();
    let subject = non_blank("subject").unwrap_or_else(|| fallback_subject.trim().to_string());
    if subject.is_empty() {
        return Err("Subject metadata is required".into());
    }
    let metadata = ParsedMeta {
        subject,
        bank_name: non_blank("bankname").or_else(|| {
            fallback_name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
        }),
        version: non_blank("version").unwrap_or_else(|| "1.0".into()),
        author: non_blank("author"),
    };

    let mut questions = Vec::new();
    for (index, row) in data_rows.iter().enumerate() {
        let r = normalize_row(&headers, row);
        let get = |k: &str| r.get(k).cloned().unwrap_or_default();
        let (text, id, answer_raw) = (get("question"), get("id"), get("answer"));
        if text.is_empty() && id.is_empty() && answer_raw.is_empty() {
            continue;
        }
        let row_number = start_row + index + 2;
        if text.is_empty() {
            return Err(format!(
                "Row {row_number} in Questions sheet is missing \"question\" text"
            ));
        }
        let choices = parse_choices_cell(&get("choices"));
        let answer = parse_answer_cell(&answer_raw, choices.as_ref());
        let non_empty = |s: String| (!s.is_empty()).then_some(s);
        let declared_type = non_empty(get("type")).unwrap_or_else(|| {
            if choices.as_ref().is_some_and(|c| !c.is_empty()) {
                "multiple-choice"
            } else {
                "short-answer"
            }
            .into()
        });
        let q = QuestionInput {
            question_type: infer_question_type(choices.as_ref(), &answer, Some(&declared_type))
                .into(),
            r#type: Some(declared_type),
            difficulty: non_empty(get("difficulty")).or_else(|| Some("Trung bình".into())),
            chapter: non_empty(get("chapter")),
            question: text,
            image_url: non_empty(get("imageurl")),
            choices,
            answer,
            explanation: non_empty(get("explanation")),
        };
        questions.push(
            q.validate_lenient()
                .map_err(|e| format!("Invalid question bank Excel data: row {row_number}: {e}"))?,
        );
    }

    Ok(ParsedBank {
        metadata,
        templates: default_templates(),
        questions,
    })
}

// ---------- export ----------

/// Choices/answers containing `|`, a newline or outer whitespace are written as a JSON array.
fn join_or_json(items: &[String]) -> String {
    let needs_json = items
        .iter()
        .any(|i| i.contains('|') || i.contains('\n') || i != i.trim());
    if needs_json {
        serde_json::to_string(items).unwrap_or_default()
    } else {
        items.join(" | ")
    }
}

pub fn serialize_choices(choices: Option<&Vec<String>>) -> String {
    match choices {
        Some(c) if !c.is_empty() => join_or_json(c),
        _ => String::new(),
    }
}

pub fn serialize_answer(answer: &Value) -> String {
    match answer {
        Value::String(s) => s.clone(),
        Value::Array(items) => join_or_json(
            &items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect::<Vec<_>>(),
        ),
        other => other.to_string(),
    }
}

pub fn export_bank_json(bank: &BankDetail) -> String {
    let mut metadata = Map::new();
    metadata.insert("subject".into(), json!(bank.subject_name));
    metadata.insert("bankName".into(), json!(bank.title));
    metadata.insert("version".into(), json!(bank.version));
    if let Some(a) = &bank.author {
        metadata.insert("author".into(), json!(a));
    }

    let templates: Vec<Value> = bank
        .templates
        .iter()
        .map(|t| {
            let mut m = Map::new();
            m.insert("id".into(), json!(t.id));
            m.insert("name".into(), json!(t.name));
            if let Some(d) = &t.description {
                m.insert("description".into(), json!(d));
            }
            m.insert("mode".into(), json!(t.mode));
            if let Some(s) = t.time_limit_seconds {
                m.insert("timeLimitSeconds".into(), json!(s));
            }
            m.insert("shuffleQuestions".into(), json!(t.shuffle_questions));
            m.insert("shuffleAnswers".into(), json!(t.shuffle_answers));
            m.insert("rules".into(), json!(t.rules));
            Value::Object(m)
        })
        .collect();

    let questions: Vec<Value> = bank
        .questions
        .iter()
        .map(|q| {
            let mut m = Map::new();
            m.insert("id".into(), json!(q.id));
            m.insert("type".into(), json!(q.r#type));
            m.insert("questionType".into(), json!(q.question_type));
            m.insert("difficulty".into(), json!(q.difficulty));
            if let Some(c) = &q.chapter {
                m.insert("chapter".into(), json!(c));
            }
            m.insert("question".into(), json!(q.question));
            if let Some(u) = &q.image_url {
                m.insert("imageUrl".into(), json!(u));
            }
            if let Some(c) = &q.choices {
                m.insert("choices".into(), json!(c));
            }
            m.insert("answer".into(), q.answer.clone());
            if let Some(e) = &q.explanation {
                m.insert("explanation".into(), json!(e));
            }
            Value::Object(m)
        })
        .collect();

    serde_json::to_string_pretty(&json!({
        "id": bank.id,
        "metadata": metadata,
        "examTemplates": templates,
        "questions": questions,
    }))
    .unwrap_or_default()
}

pub fn export_bank_xlsx(bank: &BankDetail) -> Vec<u8> {
    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        ws.set_name("Questions").expect("static sheet name");
        for (c, h) in QUESTION_HEADERS.iter().enumerate() {
            ws.write_string(0, c as u16, *h).expect("header cell");
        }
        for (i, q) in bank.questions.iter().enumerate() {
            let row = (i + 1) as u32;
            let cells = [
                q.id.to_string(),
                q.r#type.clone(),
                q.difficulty.clone(),
                q.chapter.clone().unwrap_or_default(),
                q.question.clone(),
                q.image_url.clone().unwrap_or_default(),
                serialize_choices(q.choices.as_ref()),
                serialize_answer(&q.answer),
                q.explanation.clone().unwrap_or_default(),
            ];
            for (c, v) in cells.iter().enumerate() {
                ws.write_string(row, c as u16, clip_cell(v))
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
            bank.subject_name.clone(),
            bank.title.clone(),
            bank.version.clone(),
            bank.author.clone().unwrap_or_default(),
        ];
        for (c, v) in cells.iter().enumerate() {
            ws.write_string(1, c as u16, clip_cell(v))
                .expect("meta cell");
        }
    }
    wb.save_to_buffer().expect("xlsx serialisation")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Question, Template};
    use chrono::Utc;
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

    fn question(n: u128, ty: &str, choices: &[&str], answer: Value) -> Question {
        Question {
            id: Uuid::from_u128(n),
            bank_id: Uuid::nil(),
            r#type: "multiple-choice".into(),
            question_type: ty.into(),
            difficulty: "Dễ".into(),
            chapter: Some("Chapter 1".into()),
            question: format!("Question {n}?"),
            image_url: None,
            choices: Some(choices.iter().map(|c| c.to_string()).collect()),
            answer,
            explanation: Some("Because.".into()),
            position: n as i32,
        }
    }

    fn bank(questions: Vec<Question>) -> BankDetail {
        let now = Utc::now();
        BankDetail {
            id: Uuid::new_v4(),
            subject_id: Uuid::new_v4(),
            subject_name: "Computer Networks".into(),
            title: "Midterm Practice".into(),
            description: None,
            version: "2.1".into(),
            author: Some("Instructor".into()),
            templates: vec![Template {
                id: Uuid::new_v4(),
                bank_id: Uuid::nil(),
                user_id: Uuid::nil(),
                name: "Default".into(),
                description: None,
                mode: "exam".into(),
                time_limit_seconds: Some(600),
                shuffle_questions: true,
                shuffle_answers: false,
                rules: vec![ExamRule {
                    r#type: "default".into(),
                    count: 10,
                    chapter: None,
                    difficulty: None,
                }],
                is_public: false,
                pricing: "free".into(),
                school: None,
                published_at: None,
                pool_count: 0,
            }],
            questions,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn json_assigns_default_templates_and_normalises_numbers() {
        let parsed = parse_bank_json(
            r#"{"metadata":{"subject":"ITSS","bankName":"UML","version":1.5},
                "examTemplates":[],
                "questions":[{"id":1,"type":"multiple-choice","difficulty":2,
                  "question":"UML?","choices":["Unified Modeling Language","Other"],
                  "answer":"Unified Modeling Language"}]}"#,
        )
        .unwrap();
        assert_eq!(parsed.metadata.version, "1.5");
        assert_eq!(parsed.templates.len(), 3);
        assert_eq!(parsed.templates[0].name, "Luyện tập nhanh (10 câu)");
        assert_eq!(parsed.questions[0].question_type, "single");
        assert_eq!(parsed.questions[0].difficulty.as_deref(), Some("2"));
    }

    #[test]
    fn json_round_trip_keeps_questions_and_templates() {
        let b = bank(vec![
            question(1, "single", &["A", "B"], json!("A")),
            question(2, "multiple", &["A", "B", "C"], json!(["A", "C"])),
        ]);
        let parsed = parse_bank_json(&export_bank_json(&b)).unwrap();
        assert_eq!(parsed.metadata.subject, "Computer Networks");
        assert_eq!(
            parsed.metadata.bank_name.as_deref(),
            Some("Midterm Practice")
        );
        assert_eq!(parsed.metadata.author.as_deref(), Some("Instructor"));
        assert_eq!(parsed.questions.len(), 2);
        assert_eq!(parsed.questions[1].question_type, "multiple");
        assert_eq!(parsed.questions[1].answer, json!(["A", "C"]));
        assert_eq!(parsed.templates.len(), 1);
        assert_eq!(parsed.templates[0].mode, "exam");
        assert_eq!(parsed.templates[0].time_limit_seconds, Some(600));
    }

    #[test]
    fn json_rejects_bad_payloads() {
        assert_eq!(
            parse_bank_json("{bad json").unwrap_err(),
            "Invalid JSON format"
        );
        assert!(parse_bank_json(r#"[{"cards": []}]"#).is_err());
        for subject in ["", "   "] {
            let err = parse_bank_json(&format!(
                r#"{{"metadata":{{"subject":"{subject}","version":"1.0"}},"questions":[]}}"#
            ))
            .unwrap_err();
            assert!(err.contains("metadata.subject"), "{err}");
        }
    }

    #[test]
    fn json_validates_image_urls() {
        let with_url = |url: &str| {
            parse_bank_json(&format!(
                r#"{{"metadata":{{"subject":"S"}},"questions":[{{"question":"q","choices":["A","B"],"answer":"A","imageUrl":"{url}"}}]}}"#
            ))
        };
        assert!(with_url(" /images/a.png ").is_ok());
        assert!(with_url("https://example.com/a.png").is_ok());
        assert!(with_url("   ").is_ok());
        for bad in [
            "javascript:alert(1)",
            "//evil.com/a.png",
            "data:image/png;base64,abc",
            "not-a-valid-url",
        ] {
            assert!(with_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn xlsx_multibyte_cell_under_char_limit_round_trips() {
        // 15,000 chars = 45,000 bytes: over the limit in bytes, well under it in chars
        let text: String = "日本語ăâđ".chars().cycle().take(15_000).collect();
        let mut q = question(1, "single", &["A", "B"], json!("A"));
        q.question = text.clone();
        let parsed = parse_bank_xlsx(&export_bank_xlsx(&bank(vec![q])), "Fallback", None).unwrap();
        assert_eq!(parsed.questions[0].question, text);
    }

    #[test]
    fn xlsx_round_trip_with_pipes_in_choices() {
        let mut q3 = question(3, "single", &["&&", "a|b", "!"], json!("a|b"));
        q3.chapter = None;
        let b = bank(vec![
            question(
                1,
                "single",
                &["Physical", "Network", "Transport"],
                json!("Network"),
            ),
            question(
                2,
                "multiple",
                &["TCP", "UDP", "ICMP"],
                json!(["TCP", "UDP"]),
            ),
            q3,
        ]);
        let parsed =
            parse_bank_xlsx(&export_bank_xlsx(&b), "Fallback", Some("Fallback Bank")).unwrap();
        assert_eq!(parsed.metadata.subject, "Computer Networks");
        assert_eq!(
            parsed.metadata.bank_name.as_deref(),
            Some("Midterm Practice")
        );
        assert_eq!(parsed.metadata.version, "2.1");
        assert_eq!(parsed.questions.len(), 3);
        assert_eq!(parsed.questions[0].answer, json!("Network"));
        assert_eq!(parsed.questions[1].question_type, "multiple");
        assert_eq!(parsed.questions[1].answer, json!(["TCP", "UDP"]));
        assert_eq!(
            parsed.questions[2].choices.as_deref(),
            Some(&["&&".to_string(), "a|b".into(), "!".into()][..])
        );
        assert_eq!(parsed.questions[2].answer, json!("a|b"));
        assert_eq!(parsed.questions[2].chapter, None);
    }

    #[test]
    fn xlsx_export_headers_are_exact() {
        let bytes = export_bank_xlsx(&bank(vec![]));
        let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).unwrap();
        let range = wb.worksheet_range("Questions").unwrap();
        let header: Vec<String> = range
            .rows()
            .next()
            .unwrap()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert_eq!(
            header.join(","),
            "id,type,difficulty,chapter,question,imageUrl,choices,answer,explanation"
        );
        assert!(wb.sheet_names().contains(&"Metadata".to_string()));
    }

    #[test]
    fn xlsx_pipe_answers_and_fallback_metadata() {
        let bytes = xlsx_with(&[(
            "Questions",
            vec![
                vec![
                    "id",
                    "type",
                    "difficulty",
                    "chapter",
                    "question",
                    "imageUrl",
                    "choices",
                    "answer",
                    "explanation",
                ],
                vec![
                    "q-pipe",
                    "multi-choice",
                    "Trung bình",
                    "Ch 3",
                    "Pick A and C",
                    "",
                    "Option A | Option B | Option C",
                    "Option A | Option C",
                    "Both",
                ],
            ],
        )]);
        let parsed = parse_bank_xlsx(&bytes, "Operating Systems", Some("Quiz 1")).unwrap();
        assert_eq!(parsed.metadata.subject, "Operating Systems");
        assert_eq!(parsed.metadata.bank_name.as_deref(), Some("Quiz 1"));
        assert_eq!(parsed.metadata.version, "1.0");
        assert_eq!(parsed.questions[0].answer, json!(["Option A", "Option C"]));
        assert_eq!(parsed.questions[0].question_type, "multiple");
        assert_eq!(parsed.questions[0].r#type.as_deref(), Some("multi-choice"));
    }

    #[test]
    fn xlsx_capitalised_headers_on_first_sheet() {
        let bytes = xlsx_with(&[(
            "Sheet1",
            vec![
                vec!["Question", "Choices", "Answer"],
                vec!["What is 2 + 2?", "3 | 4 | 5", "4"],
            ],
        )]);
        let parsed = parse_bank_xlsx(&bytes, "Math", None).unwrap();
        assert_eq!(parsed.questions.len(), 1);
        assert_eq!(
            parsed.questions[0].choices.as_deref(),
            Some(&["3".to_string(), "4".into(), "5".into()][..])
        );
        assert_eq!(parsed.questions[0].answer, json!("4"));
        assert_eq!(parsed.questions[0].question_type, "single");
    }

    #[test]
    fn xlsx_row_without_question_text_is_an_error() {
        let bytes = xlsx_with(&[(
            "Questions",
            vec![
                vec!["id", "question", "choices", "answer"],
                vec!["a", "Fine?", "x | y", "x"],
                vec!["b", "", "x | y", "x"],
            ],
        )]);
        assert_eq!(
            parse_bank_xlsx(&bytes, "S", None).unwrap_err(),
            "Row 3 in Questions sheet is missing \"question\" text"
        );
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
                parse_bank_xlsx(&bytes, "S", None)
                    .unwrap_err()
                    .contains("too large")
            );
            assert!(started.elapsed().as_secs() < 2);
        }
    }

    /// Rewrites every entry of `bytes` (stored, uncompressed) with `from` replaced by `to`.
    fn patch_xlsx(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
        use std::io::{Read, Write};
        let mut src = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for i in 0..src.len() {
            let mut f = src.by_index(i).unwrap();
            let mut data = String::new();
            f.read_to_string(&mut data).unwrap();
            out.start_file(f.name().unwrap(), opts).unwrap();
            out.write_all(data.replace(from, to).as_bytes()).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    #[test]
    fn xlsx_oversized_cell_is_rejected() {
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(0, 0, "question").unwrap();
        ws.write_string(1, 0, "MARKER").unwrap();
        let bytes = patch_xlsx(&wb.save_to_buffer().unwrap(), "MARKER", &"x".repeat(35_000));
        assert_eq!(
            parse_bank_xlsx(&bytes, "S", None).unwrap_err(),
            "Excel cell exceeds maximum length"
        );
    }

    #[test]
    fn xlsx_cumulative_text_is_rejected() {
        // 600 legal cells x 32,000 bytes ~ 19 MB of text
        let cell = "y".repeat(32_000);
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(0, 0, "question").unwrap();
        for r in 1..=600 {
            ws.write_string(r, 0, &cell).unwrap();
        }
        assert!(
            parse_bank_xlsx(&wb.save_to_buffer().unwrap(), "S", None)
                .unwrap_err()
                .contains("too large")
        );
    }

    #[test]
    fn zip_bounds_reject_many_entries_and_big_entries() {
        use std::io::Write;
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let build = |names: usize, size: usize| {
            let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..names {
                z.start_file(format!("f{i}"), opts).unwrap();
                z.write_all(&vec![0u8; size]).unwrap();
            }
            z.finish().unwrap().into_inner()
        };
        let msg = "Excel file exceeds maximum uncompressed size limit";
        assert_eq!(check_xlsx_zip_bounds(&build(201, 1)).unwrap_err(), msg);
        assert_eq!(check_xlsx_zip_bounds(&build(1, 17 << 20)).unwrap_err(), msg);
        assert_eq!(check_xlsx_zip_bounds(&build(3, 12 << 20)).unwrap_err(), msg);
        assert!(check_xlsx_zip_bounds(&build(2, 1)).is_ok());
    }

    #[test]
    fn xlsx_without_question_column_or_subject_fails() {
        let no_col = xlsx_with(&[("Sheet1", vec![vec!["foo", "bar"], vec!["1", "2"]])]);
        assert!(
            parse_bank_xlsx(&no_col, "S", None)
                .unwrap_err()
                .contains("\"question\" column")
        );
        let ok = xlsx_with(&[(
            "Questions",
            vec![vec!["question", "answer"], vec!["Q?", "free text"]],
        )]);
        assert_eq!(
            parse_bank_xlsx(&ok, "  ", None).unwrap_err(),
            "Subject metadata is required"
        );
        assert_eq!(
            parse_bank_xlsx(b"not a zip", "S", None).unwrap_err(),
            "Invalid Excel file"
        );
    }

    #[test]
    fn json_encoded_choices_with_pipe_parse_back() {
        let raw = serialize_choices(Some(&vec!["a|b".into(), "c".into()]));
        assert_eq!(raw, r#"["a|b","c"]"#);
        assert_eq!(
            parse_choices_cell(&raw),
            Some(vec!["a|b".to_string(), "c".to_string()])
        );
        assert_eq!(
            serialize_choices(Some(&vec!["a".into(), "b".into()])),
            "a | b"
        );
        assert_eq!(serialize_answer(&json!(["a", " b"])), r#"["a"," b"]"#);
    }
    #[test]
    fn json_import_keeps_questions_with_missing_choices() {
        let parsed = parse_bank_json(
            r#"{"metadata":{"subject":"S"},"questions":[
              {"type":"multiple-choice","question":"one choice","choices":["only"],"answer":"only"},
              {"type":"multiple-choice","question":"ocr gap","answer":"Unknown"},
              {"type":"default","question":"typed answer","answer":"free"}]}"#,
        )
        .unwrap();
        let types: Vec<_> = parsed
            .questions
            .iter()
            .map(|q| q.question_type.as_str())
            .collect();
        assert_eq!(types, ["single", "single", "fill_in_blank"]);
        assert_eq!(parsed.questions[1].choices, None);
        assert_eq!(parsed.questions[1].answer, json!("Unknown"));
    }
}
