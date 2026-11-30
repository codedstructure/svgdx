mod attrs;
mod elref;

use std::fmt::{self, Display};
use std::ops::Deref;

pub use attrs::{AttrMap, ClassList, StyleMap};
pub use elref::{
    ElRef, LayoutRef, extract_elref, extract_elref_token, extract_layoutref, extract_urlref,
    layoutref_split, layoutref_token_len,
};

use crate::{Error, Result};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrderIndex(Vec<usize>);

impl OrderIndex {
    pub fn new(idx: usize) -> Self {
        Self(vec![idx])
    }

    pub fn depth(&self) -> usize {
        self.0.len()
    }

    pub fn step(&mut self) {
        if let Some(v) = self.0.last_mut() {
            *v += 1;
        }
    }

    pub fn down(&mut self) {
        *self = self.with_index(1);
    }

    pub fn up(&mut self) {
        self.0.pop().expect("OrderIndex underflow");
    }

    pub fn with_sub_index(&self, other: &Self) -> Self {
        let mut new_idx = self.0.clone();
        new_idx.extend(other.0.iter());

        Self(new_idx)
    }

    pub fn with_index(&self, idx: usize) -> Self {
        let mut new_idx = self.0.clone();
        new_idx.push(idx);

        Self(new_idx)
    }

    /// is `other` a strict prefix of self?
    pub fn has_prefix(&self, other: &Self) -> bool {
        // other is shorter and all elements match
        other.0.len() < self.0.len() && self.0.iter().zip(other.0.iter()).all(|(a, b)| a == b)
    }

    pub fn common_prefix(&self, other: &Self) -> Self {
        let mut prefix = Vec::new();
        for (a, b) in self.0.iter().zip(other.0.iter()) {
            if a == b {
                prefix.push(*a);
            } else {
                break;
            }
        }
        Self(prefix)
    }

    // Given {1.2.2.4.5}, return [{1}, {1.2}, {1.2.2}, {1.2.2.4}]
    pub fn ancestors(&self) -> Vec<Self> {
        let mut ancestors = Vec::new();
        for i in 1..self.0.len() {
            ancestors.push(Self(self.0[..i].to_vec()));
        }
        ancestors
    }
}

impl Display for OrderIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{")?;
        for (i, v) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, ".")?;
            }
            write!(f, "{v}")?;
        }
        write!(f, "}}")
    }
}

/// A valid variable name: a non-empty string starting with a letter or underscore,
/// followed by letters, digits, or underscores.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VarName(String);

impl std::str::FromStr for VarName {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let first_char = s
            .chars()
            .next()
            .ok_or_else(|| Error::Parse(format!("Empty variable name: '{s}'")))?;
        let valid = s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && (first_char.is_ascii_alphabetic() || first_char == '_');
        if !valid {
            return Err(Error::Parse(format!(
                "Invalid variable name '{s}' (format: '[a-zA-Z_][a-zA-Z0-9_]*')'"
            )));
        }
        Ok(VarName(s.to_string()))
    }
}

impl Deref for VarName {
    type Target = String;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_order_index() {
        let idx_default = OrderIndex::default();
        let idx0 = OrderIndex::new(0);
        let idx1 = OrderIndex::new(1);
        let idx2 = OrderIndex::new(2);
        assert!(idx_default < idx0);
        assert!(idx1 < idx2);
        assert!(idx1 < idx1.with_sub_index(&idx1));
        assert!(idx1 < idx1.with_sub_index(&idx1).with_sub_index(&idx1));

        let subidx1 = OrderIndex::new(101);
        let subidx2 = OrderIndex::new(102);
        assert!(idx1.with_sub_index(&subidx1) < idx1.with_sub_index(&subidx2));
        assert!(idx1.with_sub_index(&subidx2) < idx2);
        assert!(idx1.with_sub_index(&subidx2) < idx2.with_sub_index(&subidx1));
    }

    #[test]
    fn test_order_index_prefix() {
        let idx1 = OrderIndex(vec![1]);
        let idx2 = OrderIndex(vec![1, 2]);
        let idx3 = OrderIndex(vec![1, 2, 1]);
        let idx4 = OrderIndex(vec![1, 2, 2]);
        assert!(idx2.has_prefix(&idx1));
        assert!(idx3.has_prefix(&idx1));
        assert!(idx3.has_prefix(&idx2));
        assert!(idx4.has_prefix(&idx1));
        assert!(idx4.has_prefix(&idx2));
        assert!(!idx4.has_prefix(&idx3));
        assert!(!idx1.has_prefix(&idx2));
        assert!(!idx1.has_prefix(&idx3));
        // x is not a prefix of x
        assert!(!idx1.has_prefix(&idx1));
    }

    #[test]
    fn test_varname() {
        for (s, exp) in [
            ("abc", Some("abc")),
            ("Var_123", Some("Var_123")),
            ("_var123_", Some("_var123_")),
            ("123abc", None),
            ("var-1", None),
            ("var 1", None),
            ("", None),
        ] {
            assert_eq!(
                s.parse::<VarName>().ok().map(|v| v.0),
                exp.map(|e| e.to_string())
            );
        }
    }
}
