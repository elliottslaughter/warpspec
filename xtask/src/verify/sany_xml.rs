//! Renders the XML that SANY's `tla2sany.xml.XMLExporter` writes into the normalized dump
//! lines `warpspec-syntax` produces, following the rules documented in `syntax/src/dump.rs`

use std::collections::HashMap;

use color_eyre::eyre::{Context, Result, eyre};
use roxmltree::{Document, Node};

/// The root module's dump: one line per selected context entry, sorted
pub fn render(xml: &str) -> Result<Vec<String>> {
    let doc = Document::parse(xml).wrap_err("parsing XMLExporter output")?;
    let modules = doc.root_element();
    let root = child(modules, "RootModule")
        .and_then(|n| n.text())
        .map(str::trim)
        .ok_or_else(|| eyre!("no RootModule element"))?;
    let context = child(modules, "context").ok_or_else(|| eyre!("no context element"))?;

    let entries: Vec<(&str, Node)> = context
        .children()
        .filter(|n| n.has_tag_name("entry"))
        .filter_map(|entry| {
            let uid = child(entry, "UID")?.text()?.trim();
            let element = entry
                .children()
                .find(|n| n.is_element() && !n.has_tag_name("UID"))?;
            Some((uid, element))
        })
        .collect();
    let targets: HashMap<&str, String> = entries
        .iter()
        .map(|&(uid, element)| {
            let tag = element.tag_name().name();
            let name = child(element, "uniquename")
                .and_then(|n| n.text())
                .unwrap_or("_");
            let target = match (filename(element), begin(element)) {
                (Some(file), Some((line, col))) if file == root => {
                    format!("{tag}:{name}@{line}:{col}")
                }
                (Some(file), Some((line, col))) if file != BUILTINS => {
                    format!("{tag}:{name}@{file}:{line}:{col}")
                }
                _ => format!("{tag}:{name}"),
            };
            (uid, target)
        })
        .collect();

    let renderer = Renderer { targets };
    let mut lines: Vec<String> = entries
        .iter()
        .filter(|(_, element)| filename(*element) == Some(root))
        .map(|&(_, element)| renderer.element(element))
        .collect();
    lines.sort();
    Ok(lines)
}

/// The pseudo-module SANY's built-in operators are located in
const BUILTINS: &str = "--TLA+ BUILTINS--";

fn child<'a, 'input>(node: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|n| n.has_tag_name(tag))
}

fn filename<'a>(element: Node<'a, '_>) -> Option<&'a str> {
    child(element, "location")
        .and_then(|loc| child(loc, "filename"))
        .and_then(|n| n.text())
        .map(str::trim)
}

/// The begin line and column of an element's `location`
fn begin<'a>(element: Node<'a, '_>) -> Option<(&'a str, &'a str)> {
    let loc = child(element, "location")?;
    let begin = |axis| {
        child(loc, axis)
            .and_then(|n| child(n, "begin"))
            .and_then(|n| n.text())
            .map(str::trim)
    };
    Some((begin("line")?, begin("column")?))
}

struct Renderer<'a> {
    /// UID to the rendered reference of the entry it names
    targets: HashMap<&'a str, String>,
}

impl Renderer<'_> {
    fn element(&self, node: Node) -> String {
        let tag = node.tag_name().name();
        let kids: Vec<Node> = node
            .children()
            .filter(|n| n.is_element())
            .filter(|n| !n.has_tag_name("location") && !n.has_tag_name("pre-comments"))
            .collect();

        if tag.ends_with("Ref")
            && let [uid] = kids.as_slice()
            && uid.has_tag_name("UID")
        {
            let id = uid.text().unwrap_or("").trim();
            return match self.targets.get(id) {
                Some(target) => target.clone(),
                None => format!("{tag}:?{id}"),
            };
        }

        if kids.is_empty() {
            // not trimmed: a string value's spaces are part of it
            let text = node.text().unwrap_or("");
            if text.is_empty() {
                return format!("({tag})");
            }
            let quoted = serde_json::to_string(text).expect("a string serializes");
            return format!("{tag}={quoted}");
        }

        let mut parts: Vec<String> = kids.iter().map(|&k| self.element(k)).collect();
        // SANY lists a module's symbols and an instance's substitutions in hash order
        if tag == "ModuleNode" || tag == "substs" {
            parts.sort();
        }
        format!("({tag} {})", parts.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::render;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<modules>
  <RootModule>T</RootModule>
  <context>
    <entry>
      <UID>1</UID>
      <BuiltInKind>
        <location><column><begin>0</begin><end>0</end></column><line><begin>0</begin><end>0</end></line><filename>--TLA+ BUILTINS--</filename></location>
        <level>0</level>
        <uniquename>=</uniquename>
        <arity>2</arity>
      </BuiltInKind>
    </entry>
    <entry>
      <UID>2</UID>
      <OpDeclNode>
        <location><column><begin>10</begin><end>10</end></column><line><begin>2</begin><end>2</end></line><filename>T</filename></location>
        <level>1</level>
        <uniquename>x</uniquename>
        <arity>0</arity>
        <kind>3</kind>
      </OpDeclNode>
    </entry>
    <entry>
      <UID>3</UID>
      <UserDefinedOpKind>
        <location><column><begin>1</begin><end>13</end></column><line><begin>3</begin><end>3</end></line><filename>T</filename></location>
        <pre-comments>a comment</pre-comments>
        <level>1</level>
        <uniquename>Init</uniquename>
        <arity>0</arity>
        <body>
          <OpApplNode>
            <location><column><begin>9</begin><end>13</end></column><line><begin>3</begin><end>3</end></line><filename>T</filename></location>
            <level>1</level>
            <operator><BuiltInKindRef><UID>1</UID></BuiltInKindRef></operator>
            <operands>
              <OpApplNode>
                <level>1</level>
                <operator><OpDeclNodeRef><UID>2</UID></OpDeclNodeRef></operator>
                <operands/>
              </OpApplNode>
              <StringNode><level>0</level><StringValue> a "q"</StringValue></StringNode>
            </operands>
          </OpApplNode>
        </body>
        <params/>
      </UserDefinedOpKind>
    </entry>
  </context>
</modules>"#;

    #[test]
    fn renders_selected_entries_with_refs_and_leaves() {
        let lines = render(SAMPLE).unwrap();
        assert_eq!(
            lines,
            vec![
                r#"(OpDeclNode level="1" uniquename="x" arity="0" kind="3")"#.to_owned(),
                concat!(
                    r#"(UserDefinedOpKind level="1" uniquename="Init" arity="0" "#,
                    r#"(body (OpApplNode level="1" (operator BuiltInKind:=) "#,
                    r#"(operands (OpApplNode level="1" (operator OpDeclNode:x@2:10) (operands)) "#,
                    r#"(StringNode level="0" StringValue=" a \"q\"")))) (params))"#
                )
                .to_owned(),
            ]
        );
    }
}
