use crate::errors::{Error, Result};
use std::fmt::{self, Display};
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

/// `OrderedMap` - an order preserving map for low-cardinality string pairs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderedMap(Vec<(String, String)>);

impl FromIterator<(std::string::String, std::string::String)> for OrderedMap {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl OrderedMap {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Insert-or-update the given key/value into the `AttrMap`.
    /// If the key is already present, update in place; otherwise append.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, v)) = self.0.iter_mut().find(|(k, _)| *k == key) {
            *v = value;
        } else {
            self.0.push((key, value));
        }
    }

    pub fn extend(&mut self, other: &Self) {
        for (k, v) in &other.0 {
            self.insert(k.clone(), v.clone());
        }
    }

    /// Insert-or-update the given key/value into the `AttrMap`.
    /// If the key is already present, update in place; otherwise append.
    pub fn insert_first(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        if !self.contains_key(&key) {
            self.insert(key, value.into());
        }
    }

    pub fn contains_key(&self, key: impl Into<String>) -> bool {
        let key = key.into();
        self.0.iter().any(|(k, _)| *k == key)
    }

    pub fn get(&self, key: impl Into<String>) -> Option<&str> {
        let key = key.into();
        self.0
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_ref())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> + '_ {
        self.0.iter().map(|(k, v)| (k.as_ref(), v.as_ref()))
    }

    pub fn pop(&mut self, key: impl Into<String>) -> Option<String> {
        let key = key.into();
        if let Some(pos) = self.0.iter().position(|(k, _)| *k == key) {
            Some(self.0.remove(pos).1)
        } else {
            None
        }
    }

    pub fn to_vec(&self) -> Vec<(String, String)> {
        self.0.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
}

/// `AttrMap` - an order preserving map for storing element attributes.
///
/// Reordered on insert to provide partial ordering of attributes,
/// e.g. 'id' before 'x' before 'width', etc.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AttrMap {
    attrs: OrderedMap,
}

impl Deref for AttrMap {
    type Target = OrderedMap;

    fn deref(&self) -> &Self::Target {
        &self.attrs
    }
}
impl DerefMut for AttrMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.attrs
    }
}

impl Display for AttrMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, (k, v)) in self.attrs.iter().enumerate() {
            write!(f, r#"{k}="{v}""#)?;
            if idx < self.attrs.len() - 1 {
                write!(f, " ")?;
            }
        }
        Ok(())
    }
}

impl AttrMap {
    pub fn new() -> Self {
        Self {
            attrs: OrderedMap::new(),
        }
    }

    fn priority(key: &str) -> usize {
        match key {
            "id" => 0,
            "version" => 1,
            "xmlns" => 2,
            "href" => 3,
            "x" => 4,
            "cx" => 5,
            "x1" => 6,
            "y" => 7,
            "cy" => 8,
            "y1" => 9,
            "x2" => 10,
            "y2" => 11,
            "width" => 12,
            "height" => 13,
            "rx" => 14,
            "ry" => 15,
            "r" => 16,
            _ => usize::MAX,
        }
    }

    fn reorder(&mut self) {
        self.attrs.0.sort_by_key(|(k, _)| Self::priority(k));
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attrs.insert(key, value);
        // TODO: if many attributes are being inserted, might want to defer this
        self.reorder();
    }
}

impl From<Vec<(String, String)>> for AttrMap {
    fn from(value: Vec<(String, String)>) -> Self {
        let mut am = Self {
            attrs: OrderedMap(value),
        };
        am.reorder();
        am
    }
}

impl FromIterator<(String, String)> for AttrMap {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        let am_vec = iter.into_iter().collect::<Vec<_>>();
        am_vec.into()
    }
}

impl IntoIterator for AttrMap {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.attrs.0.into_iter()
    }
}

impl<'s> IntoIterator for &'s AttrMap {
    type Item = (&'s str, &'s str);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'s, (String, String)>,
        fn(&(String, String)) -> (&str, &str),
    >;

    fn into_iter(self) -> Self::IntoIter {
        // can't just use a closure here because of lifetime issues
        fn to_str_pair((k, v): &(String, String)) -> (&str, &str) {
            (k.as_str(), v.as_str())
        }
        self.attrs
            .0
            .iter()
            .map(to_str_pair as fn(&(String, String)) -> (&str, &str))
    }
}

/// An order preserving map for storing element styles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleMap {
    styles: OrderedMap,
}

impl Deref for StyleMap {
    type Target = OrderedMap;

    fn deref(&self) -> &Self::Target {
        &self.styles
    }
}

impl DerefMut for StyleMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.styles
    }
}

impl Display for StyleMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, (k, v)) in self.styles.iter().enumerate() {
            write!(f, r"{k}: {v};")?;
            if idx < self.styles.len() - 1 {
                write!(f, " ")?;
            }
        }
        Ok(())
    }
}

impl FromStr for StyleMap {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let mut styles = Self::new();
        for rule in s.split(';').filter_map(|kv| {
            let mut parts = kv.splitn(2, ':');
            if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                Some((key.trim().to_string(), value.trim().to_string()))
            } else {
                None
            }
        }) {
            styles.insert(rule.0, rule.1);
        }
        Ok(styles)
    }
}

impl StyleMap {
    pub fn new() -> Self {
        Self {
            styles: OrderedMap::new(),
        }
    }

    /// Merge styles, keeping existing ones.
    pub fn merge_styles(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for (key, value) in other {
            if !merged.contains_key(key.as_str()) {
                merged.insert(key.clone(), value.clone());
            }
        }
        merged
    }

    /// Override styles with another map.
    pub fn override_with(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for (key, value) in other {
            merged.insert(key.clone(), value.clone());
        }
        merged
    }
}

impl From<Vec<(String, String)>> for StyleMap {
    fn from(value: Vec<(String, String)>) -> Self {
        Self {
            styles: OrderedMap(value),
        }
    }
}

impl FromIterator<(String, String)> for StyleMap {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        let am_vec = iter.into_iter().collect::<Vec<_>>();
        am_vec.into()
    }
}

impl IntoIterator for StyleMap {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.styles.0.into_iter()
    }
}

impl<'s> IntoIterator for &'s StyleMap {
    type Item = (&'s String, &'s String);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'s, (String, String)>,
        fn(&(String, String)) -> (&String, &String),
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.styles.0.iter().map(|(k, v)| (k, v))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassList {
    classes: Vec<String>,
}

impl ClassList {
    pub fn new() -> Self {
        Self {
            classes: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.classes.clear();
    }

    /// Insert the given class into the `ClassList`.
    pub fn insert(&mut self, class: impl Into<String>) {
        let class = class.into();
        if !self.classes.contains(&class) {
            self.classes.push(class);
        }
    }

    pub fn extend(&mut self, other: &Self) {
        for class in other.iter() {
            self.insert(class.clone());
        }
    }

    pub fn contains(&self, class: impl Into<String>) -> bool {
        let class = class.into();
        self.classes.contains(&class)
    }

    pub fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &String> + '_ {
        self.classes.iter()
    }

    /// Replace a class entry with a new class (or multiple space-separated)
    pub fn replace(&mut self, old: impl Into<String>, new: impl Into<String>) {
        let old = old.into();
        if self.remove(&old) {
            for class in new.into().split_whitespace() {
                self.insert(class);
            }
        }
    }

    pub fn remove(&mut self, class: impl Into<String>) -> bool {
        let class = class.into();
        if let Some(pos) = self.classes.iter().position(|c| *c == class) {
            self.classes.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn to_vec(&self) -> Vec<String> {
        self.classes.clone()
    }
}

impl Display for ClassList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClassList{:?}", self.classes)
    }
}

impl From<Vec<String>> for ClassList {
    fn from(value: Vec<String>) -> Self {
        let mut cl = Self::new();
        for class in value {
            cl.insert(class);
        }
        cl
    }
}

impl FromIterator<String> for ClassList {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> Self {
        let mut cl = Self::new();
        for class in iter {
            cl.insert(class);
        }
        cl
    }
}

impl IntoIterator for ClassList {
    type Item = String;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.classes.into_iter()
    }
}

impl<'s> IntoIterator for &'s ClassList {
    type Item = &'s String;
    type IntoIter = std::slice::Iter<'s, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.classes.iter()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_attrmap() {
        let mut am = AttrMap::new();
        am.insert("c", "1");
        am.insert("a", "2");
        am.insert("f", "3");
        am.insert("e", "4");
        am.insert("f", "30");

        assert!(am.contains_key("e"));
        assert!(!am.contains_key("z"));

        let target_state = vec![("c", "1"), ("a", "2"), ("f", "30"), ("e", "4")];

        let target_state_owned = target_state
            .iter()
            .map(|v| (v.0.to_owned(), v.1.to_owned()))
            .collect::<Vec<_>>();

        // check into_iter() works
        assert_eq!(
            am.clone().into_iter().collect::<Vec<_>>(),
            target_state_owned
        );

        assert_eq!(am.iter().collect::<Vec<_>>(), target_state);

        am.pop("a");

        assert_eq!(
            am.iter().collect::<Vec<_>>(),
            vec![("c", "1"), ("f", "30"), ("e", "4")]
        );

        // Check iteration (ref and owned) over the AttrMap works...
        let mut total = 0;
        for (_key, value) in &am {
            total += value.parse::<i32>().expect("test");
        }
        assert_eq!(total, 35);
        let mut total = 0;
        for (_key, value) in am {
            total += value.parse::<i32>().expect("test");
        }
        assert_eq!(total, 35);

        // Check FromIterator via collect()
        let two_attrs = vec![
            ("abc".to_string(), "123".to_string()),
            ("def".to_string(), "blob".to_string()),
        ];
        let am: AttrMap = two_attrs.clone().into_iter().collect();
        assert_eq!(am.to_vec(), two_attrs);
    }

    #[test]
    fn test_stylemap() {
        let mut sm = StyleMap::new();
        sm.insert("fill", "red");
        sm.insert("font-size", "12px");
        sm.insert("stroke-width", "0");
        sm.insert("fill", "blue"); // update existing key
        let expected = vec![
            ("fill".to_string(), "blue".to_string()),
            ("font-size".to_string(), "12px".to_string()),
            ("stroke-width".to_string(), "0".to_string()),
        ];
        assert_eq!(sm.to_vec(), expected);

        assert_eq!(
            format!("{sm}"),
            r#"fill: blue; font-size: 12px; stroke-width: 0;"#
        );
    }

    #[test]
    fn test_classlist() {
        let mut cl = ClassList::new();

        assert!(cl.is_empty());
        cl.insert("abc");
        cl.insert("xyz");
        cl.insert("pqr");
        assert!(!cl.is_empty());

        assert!(cl.contains("abc"));
        assert!(!cl.contains("ijk"));

        let target_state = vec!["abc".to_string(), "xyz".to_string(), "pqr".to_string()];

        assert_eq!(cl.to_vec(), target_state.clone());
        assert_eq!(format!("{cl}"), r#"ClassList["abc", "xyz", "pqr"]"#);

        let cl: ClassList = target_state.clone().into_iter().collect();
        assert_eq!(cl.to_vec(), target_state);
    }
}
