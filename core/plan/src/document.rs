//! A TOML file, and typed questions to it. An answer of the wrong type is an error that names file and line.
use crate::error::{fail, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

/// A file that was read whole.
pub struct Document {
    pub path: PathBuf,
    text: String,
    map: Map,
}
pub type Map = BTreeMap<String, Item>;
/// A value, and where it stands in the text.
#[derive(Clone)]
pub struct Item {
    pub value: Value,
    at: usize,
}
#[derive(Clone)]
pub enum Value {
    Text(String),
    Number(i64),
    Truth(bool),
    List(Vec<Item>),
    Table(Map),
    /// A float, a date or a number that is too large: nobody here asks for these.
    Other,
}

fn item(v: &Spanned<DeValue>) -> Item {
    let value = match v.get_ref() {
        DeValue::String(s) => Value::Text(s.to_string()),
        DeValue::Integer(n) => match i64::from_str_radix(n.as_str(), n.radix()) {
            Ok(n) => Value::Number(n),
            Err(_) => Value::Other,
        },
        DeValue::Boolean(b) => Value::Truth(*b),
        DeValue::Array(l) => Value::List(l.iter().map(item).collect()),
        DeValue::Table(t) => Value::Table(map(t)),
        DeValue::Float(_) | DeValue::Datetime(_) => Value::Other,
    };
    Item { value, at: v.span().start }
}
fn map(t: &DeTable) -> Map {
    t.iter().map(|(k, v)| (k.get_ref().to_string(), item(v))).collect()
}

impl Document {
    pub fn read(path: &Path) -> Result<Rc<Document>> {
        match std::fs::read_to_string(path) {
            Ok(text) => Document::parse(path, text),
            Err(e) => fail!("cannot read `{}`: {e}", path.display()),
        }
    }
    pub fn parse(path: &Path, text: String) -> Result<Rc<Document>> {
        let map = match DeTable::parse(&text) {
            Ok(table) => map(table.get_ref()),
            Err(e) => {
                let line = line_at(&text, e.span().map_or(0, |s| s.start));
                fail!("{}:{line}: {}", path.display(), e.message())
            }
        };
        Ok(Rc::new(Document { path: path.into(), text, map }))
    }
    pub fn root(&self) -> Table<'_> {
        Table { file: self, map: &self.map, name: String::new() }
    }
    pub fn folder(&self) -> &Path {
        self.path.parent().expect("a file is in a folder")
    }
}
fn line_at(text: &str, at: usize) -> usize {
    1 + text.bytes().take(at).filter(|b| *b == b'\n').count()
}

/// A table of a file, with its name for what is said about it.
#[derive(Clone)]
pub struct Table<'a> {
    pub file: &'a Document,
    pub map: &'a Map,
    name: String,
}
impl<'a> Table<'a> {
    /// Another table in its place.
    pub fn with(&self, map: &'a Map) -> Table<'a> {
        Table { map, ..self.clone() }
    }
    fn full(&self, key: &str) -> String {
        if self.name.is_empty() {
            key.into()
        } else {
            format!("{}.{key}", self.name)
        }
    }
    /// The file and line of `item`.
    pub fn place(&self, item: &Item) -> String {
        format!("{}:{}", self.file.path.display(), line_at(&self.file.text, item.at))
    }
    fn wrong<T>(&self, key: &str, item: &Item, wanted: &str) -> Result<T> {
        fail!("{}: `{}` has to be {wanted}", self.place(item), self.full(key))
    }
    pub fn get(&self, key: &str) -> Option<&'a Item> {
        self.map.get(key)
    }
    /// The value of `key`, or of the older `key` with underscores.
    pub fn either(&self, key: &str) -> Option<&'a Item> {
        self.get(key).or_else(|| self.get(&key.replace('-', "_")))
    }
    pub fn text(&self, key: &str) -> Result<Option<&'a str>> {
        match self.either(key) {
            None => Ok(None),
            Some(Item { value: Value::Text(s), .. }) => Ok(Some(s)),
            Some(i) => self.wrong(key, i, "a string"),
        }
    }
    pub fn truth(&self, key: &str) -> Result<Option<bool>> {
        match self.either(key) {
            None => Ok(None),
            Some(Item { value: Value::Truth(b), .. }) => Ok(Some(*b)),
            Some(i) => self.wrong(key, i, "true or false"),
        }
    }
    pub fn number(&self, key: &str) -> Result<Option<i64>> {
        match self.either(key) {
            None => Ok(None),
            Some(Item { value: Value::Number(n), .. }) => Ok(Some(*n)),
            Some(i) => self.wrong(key, i, "a number"),
        }
    }
    pub fn texts(&self, key: &str) -> Result<Option<Vec<String>>> {
        let Some(i) = self.either(key) else { return Ok(None) };
        let Value::List(l) = &i.value else {
            return self.wrong(key, i, "a list of strings");
        };
        let text = |i: &Item| match &i.value {
            Value::Text(s) => Ok(s.clone()),
            _ => self.wrong(key, i, "a list of strings"),
        };
        l.iter().map(text).collect::<Result<_>>().map(Some)
    }
    pub fn table(&self, key: &str) -> Result<Option<Table<'a>>> {
        match self.either(key) {
            None => Ok(None),
            Some(Item { value: Value::Table(map), .. }) => {
                Ok(Some(Table { file: self.file, map, name: self.full(key) }))
            }
            Some(i) => self.wrong(key, i, "a table"),
        }
    }
    /// All tables of `[[key]]`.
    pub fn tables(&self, key: &str) -> Result<Vec<Table<'a>>> {
        let Some(i) = self.either(key) else { return Ok(vec![]) };
        let Value::List(l) = &i.value else {
            return self.wrong(key, i, "a list of tables");
        };
        let table = |i: &'a Item| match &i.value {
            Value::Table(map) => Ok(Table { file: self.file, map, name: self.full(key) }),
            _ => self.wrong(key, i, "a list of tables"),
        };
        l.iter().map(table).collect()
    }
    /// Each key with the table that it names. All must be tables.
    pub fn each_table(&self) -> Result<Vec<(&'a str, Table<'a>)>> {
        self.map
            .keys()
            .map(|k| match &self.map[k].value {
                Value::Table(map) => Ok((k.as_str(), Table { file: self.file, map, name: self.full(k) })),
                _ => self.wrong(k, &self.map[k], "a table"),
            })
            .collect()
    }
}
