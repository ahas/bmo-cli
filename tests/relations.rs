//! The relations `bmo` declares (`relations.toml`): every line stands inside the unit's own namespace under a
//! subject the account service takes, and the key `bmo` calls under is the unit's own.

use serde::Deserialize;

const DECLARED: &str = include_str!("../relations.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
  #[serde(default)]
  relation: Vec<Line>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
  subject: String,
  relation: String,
  object: String,
  why: String,
}

fn declared() -> Vec<Line> {
  toml::from_str::<File>(DECLARED)
    .expect("relations.toml reads as the declaration reads it")
    .relation
}

#[test]
fn every_declared_object_stands_inside_the_units_own_namespace() {
  for line in declared() {
    assert!(line.object.starts_with("cli/"), "{} is outside the namespace `cli`", line.object);
    assert!(!line.why.trim().is_empty(), "{} has no why", line.object);
  }
}

#[test]
fn every_declared_subject_is_of_a_kind_the_account_service_takes() {
  for line in declared() {
    let allowed = line.subject.starts_with("service:")
      || matches!(line.subject.as_str(), "public:anyone" | "user:*" | "system:root")
      || line.subject.contains('/');

    assert!(allowed, "{} is no subject a declaration may name", line.subject);
    assert!(
      ["owner", "editor", "viewer", "member", "admin", "act_for"].contains(&line.relation.as_str()),
      "{} is no relation",
      line.relation
    );
  }
}

#[test]
fn the_key_bmo_calls_under_is_the_namespace_the_file_names() {
  assert_eq!(bmo_cli::tool_use::ground::NAMESPACE, "cli");
}
