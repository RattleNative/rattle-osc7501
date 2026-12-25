//! Snapshot declarations in the Rust-compatible copy of the Rattle sources.
use quote::{ToTokens, quote};
use std::{env, fs, path::Path};
use syn::{Attribute, Fields, ImplItem, Item, Visibility};

fn public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn declarations(source: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let keep = |a: &Attribute| !a.path().is_ident("doc");
    for item in syn::parse_file(source).unwrap().items {
        let tokens = match item {
            Item::Fn(f) if public(&f.vis) => f.sig.into_token_stream(),
            Item::Use(u) if public(&u.vis) => {
                let tree = u.tree;
                quote!(pub use #tree)
            }
            Item::Const(mut c) if public(&c.vis) => {
                c.attrs.retain(keep);
                c.into_token_stream()
            }
            Item::Struct(mut s) if public(&s.vis) => {
                s.attrs.retain(keep);
                if let Fields::Named(fields) = &mut s.fields {
                    let opaque = fields.named.iter().any(|f| !public(&f.vis));
                    fields.named = std::mem::take(&mut fields.named)
                        .into_iter()
                        .filter(|f| public(&f.vis))
                        .collect();
                    for field in &mut fields.named {
                        field.attrs.retain(keep);
                    }
                    if opaque {
                        lines.push(format!("{} has private fields", s.ident));
                    }
                }
                s.into_token_stream()
            }
            Item::Enum(mut e) if public(&e.vis) => {
                e.attrs.retain(keep);
                for v in &mut e.variants {
                    v.attrs.retain(keep);
                }
                e.into_token_stream()
            }
            Item::Impl(mut block) => {
                let trait_impl = block.trait_.is_some();
                let members = std::mem::take(&mut block.items);
                let marker = members.is_empty();
                for member in members {
                    match member {
                        ImplItem::Fn(f) if trait_impl || public(&f.vis) => {
                            let sig = f.sig;
                            let mut signature = block.clone();
                            signature.items.push(ImplItem::Verbatim(quote!(#sig;)));
                            lines.push(signature.into_token_stream().to_string());
                        }
                        ImplItem::Fn(_) => {}
                        other => panic!("Review impl item {}", other.to_token_stream()),
                    }
                }
                if trait_impl && marker {
                    lines.push(block.into_token_stream().to_string());
                }
                continue;
            }
            Item::Mod(m) if public(&m.vis) => panic!("Review public module {}", m.ident),
            Item::Fn(_)
            | Item::Use(_)
            | Item::Const(_)
            | Item::Struct(_)
            | Item::Enum(_)
            | Item::Mod(_) => continue,
            other => panic!("Review item {}", other.to_token_stream()),
        };
        lines.push(tokens.to_string());
    }
    lines.sort();
    lines
}

fn main() {
    let root = env::args().nth(1).expect("source directory");
    let mut lines = Vec::new();
    for entry in fs::read_dir(Path::new(&root)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "rs") && !path.ends_with("tests.rs") {
            let module = path.file_stem().unwrap().to_str().unwrap();
            for declaration in declarations(&fs::read_to_string(&path).unwrap()) {
                lines.push(format!("{module}: {declaration}"));
            }
        }
    }
    assert!(!lines.is_empty());
    lines.sort();
    for line in lines {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_docs_bodies_and_private_details() {
        let a =
            "pub struct S { pub id: u8, value: u8 } impl S { pub fn id(&self) -> u8 { self.id } }";
        let b = "/// docs
            pub struct S { pub id: u8, other: bool }
            impl S { fn helper() {} pub fn id(&self) -> u8 { 0 } }";
        assert_eq!(declarations(a), declarations(b));
    }

    #[test]
    fn detect_api_changes() {
        for (old, new) in [
            ("pub fn f(_: u8) {}", "pub fn f(_: u16) {}"),
            ("pub use m::A;", "pub use m::B;"),
            ("pub enum E { A }", "pub enum E { A, B }"),
            ("pub struct S { pub id: u8 }", "pub struct S { id: u8 }"),
            ("pub const N: u8 = 1;", "pub const N: u8 = 2;"),
            (
                "impl A { pub fn f(&self) {} }",
                "impl A { pub fn f(&mut self) {} }",
            ),
            ("impl Default for A { fn default() -> Self { A } }", ""),
            ("#[derive(Clone)] pub struct S;", "pub struct S;"),
        ] {
            assert_ne!(declarations(old), declarations(new), "{old}");
        }
    }
}
