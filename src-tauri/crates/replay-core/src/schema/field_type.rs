//! Field type name parsing, mirroring Go `field_type.go` and `parser.go` maps.

use std::collections::HashMap;
use std::sync::LazyLock;

/// Parsed `fieldType`: e.g. `CUtlVector<CUtlVector<CEconItemAttribute>>` or `float32[64]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldType {
    pub base_type: String,
    pub generic_type: Option<Box<FieldType>>,
    pub pointer: bool,
    pub count: usize,
}

fn item_count(name: &str) -> Option<usize> {
    match name {
        "MAX_ITEM_STOCKS" => Some(8),
        "MAX_ABILITY_DRAFT_ABILITIES" => Some(48),
        _ => None,
    }
}

/// Mirrors the Go regexp `([^\<\[\*]+)(\<\s(.*)\s\>)?(\*)?(\[(.*)\])?`.
pub fn parse_field_type(name: &str) -> Option<FieldType> {
    // base = longest prefix up to one of < [ *
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] != b'<' && bytes[i] != b'[' && bytes[i] != b'*' {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let base_type = name[..i].to_string();
    let rest: &str = &name[i..];

    // optional generic: "\< ... \>" (the Go pattern is greedy: (.*\s).* between < and >)
    let mut rest = rest;
    let mut generic = None;
    if rest.starts_with('<') {
        let end = rest.rfind('>')?;
        let inner = rest[1..end].trim();
        generic = Some(Box::new(parse_field_type(inner)?));
        rest = &rest[end + 1..];
    }

    let mut pointer = false;
    if rest.starts_with('*') {
        pointer = true;
        rest = &rest[1..];
    }

    let mut count = 0usize;
    if rest.starts_with('[') {
        let end = rest.find(']')?;
        let inner = &rest[1..end];
        if let Some(n) = item_count(inner) {
            count = n;
        } else if let Ok(n) = inner.parse::<usize>() {
            if n > 0 {
                count = n;
            }
        } else if !inner.is_empty() {
            count = 1024;
        }
    }

    Some(FieldType {
        base_type,
        generic_type: generic,
        pointer,
        count,
    })
}

/// Types whose presence in the field means the field is stored as pointer
/// (from Go `pointerTypes`).
pub static POINTER_TYPES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    vec![
        "CBodyComponentDCGBaseAnimating",
        "CBodyComponentBaseAnimating",
        "CBodyComponentBaseAnimatingOverlay",
        "CBodyComponentBaseModelEntity",
        "CBodyComponent",
        "CBodyComponentSkeletonInstance",
        "CBodyComponentPoint",
        "CLightComponent",
        "CRenderComponent",
        "CPhysicsComponent",
    ]
});

pub fn is_pointer_type(name: &str) -> bool {
    POINTER_TYPES.contains(&name)
}

#[allow(dead_code)]
pub fn item_counts() -> HashMap<&'static str, usize> {
    let mut m = HashMap::new();
    m.insert("MAX_ITEM_STOCKS", 8);
    m.insert("MAX_ABILITY_DRAFT_ABILITIES", 48);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_and_generic() {
        let t = parse_field_type("float32").unwrap();
        assert_eq!(t.base_type, "float32");
        assert!(t.generic_type.is_none());
        assert!(!t.pointer);
        assert_eq!(t.count, 0);

        let t = parse_field_type("CUtlVector< CEconItemAttribute >").unwrap();
        assert_eq!(t.base_type, "CUtlVector");
        assert_eq!(t.generic_type.unwrap().base_type, "CEconItemAttribute");

        let t = parse_field_type("CUtlVector<CUtlVector<CEconItemAttribute>>").unwrap();
        assert_eq!(t.base_type, "CUtlVector");
        assert_eq!(
            t.generic_type
                .as_ref()
                .unwrap()
                .generic_type
                .as_ref()
                .unwrap()
                .base_type,
            "CEconItemAttribute"
        );

        let t = parse_field_type("float32[64]").unwrap();
        assert_eq!(t.count, 64);

        let t = parse_field_type("CHandle<CBaseEntity>").unwrap();
        assert_eq!(t.base_type, "CHandle");
        assert_eq!(t.generic_type.unwrap().base_type, "CBaseEntity");
    }
}
