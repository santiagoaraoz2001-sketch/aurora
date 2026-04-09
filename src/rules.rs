//! Rule data model and `RuleSet` builder.
//!
//! A `Rule` is a regex pattern + a role + scope (global or command-specific) +
//! a priority. The `RuleSet` compiles a filtered subset of rules into both an
//! individual `Vec<Regex>` and a multi-pattern `RegexSet` for the fast path.

use crate::theme::Role;
use regex::{Regex, RegexSet};

/// A pattern + role assignment. Built-in rules live in `patterns::BUILTIN` as a
/// `&'static [Rule]`. User-defined rules from config TOML get converted into
/// owned `Rule`s with leaked static strings (phase 3) — for phase 1 we only use
/// the built-in static array.
#[derive(Debug)]
pub struct Rule {
    pub name: &'static str,
    pub pattern: &'static str,
    /// If non-empty, color these capture groups with the listed roles.
    /// If empty, color the whole match with `role`.
    pub groups: &'static [(usize, Role)],
    pub role: Role,
    /// Higher = wins on overlap.
    pub priority: i32,
    pub scope: Scope,
}

#[derive(Debug)]
pub enum Scope {
    /// Active for every command.
    Global,
    /// Active only when the wrapped command's basename is in this list.
    Commands(&'static [&'static str]),
}

impl Scope {
    /// Does this scope apply to the given command basename?
    pub fn matches(&self, cmd: &str) -> bool {
        match self {
            Scope::Global => true,
            Scope::Commands(list) => list.iter().any(|&c| c == cmd),
        }
    }
}

/// Compiled, ready-to-match rule set.
///
/// Built once per command at startup; reused for every line in the run.
pub struct RuleSet {
    /// Indexed in the same order as `compiled` and the `RegexSet` patterns.
    pub rules: Vec<&'static Rule>,
    pub compiled: Vec<Regex>,
    pub set: RegexSet,
}

impl RuleSet {
    /// Build a rule set for the given command. Filters built-ins by scope and
    /// compiles the result. Panics if any pattern fails to compile, since all
    /// built-in patterns are static and tested.
    pub fn for_command(cmd: &str) -> Self {
        let mut rules: Vec<&'static Rule> = crate::patterns::BUILTIN
            .iter()
            .filter(|r| r.scope.matches(cmd))
            .collect();
        // Stable sort: ties preserve source order.
        rules.sort_by_key(|r| r.priority);

        let compiled: Vec<Regex> = rules
            .iter()
            .map(|r| {
                Regex::new(r.pattern).unwrap_or_else(|e| {
                    panic!(
                        "aurora: built-in pattern `{}` failed to compile: {}",
                        r.name, e
                    )
                })
            })
            .collect();

        let set = RegexSet::new(rules.iter().map(|r| r.pattern))
            .expect("aurora: built-in pattern set failed to compile");

        Self {
            rules,
            compiled,
            set,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_command_includes_globals() {
        let rs = RuleSet::for_command("anything");
        assert!(!rs.rules.is_empty());
        // Every built-in pattern compiled successfully.
        assert_eq!(rs.rules.len(), rs.compiled.len());
    }

    #[test]
    fn for_command_filters_by_scope() {
        let rs_cargo = RuleSet::for_command("cargo");
        let rs_other = RuleSet::for_command("ls");
        // cargo set should have at least one cargo-specific rule that ls doesn't.
        let cargo_only = rs_cargo
            .rules
            .iter()
            .filter(|r| matches!(r.scope, Scope::Commands(_)))
            .count();
        let other_only = rs_other
            .rules
            .iter()
            .filter(|r| matches!(r.scope, Scope::Commands(_)))
            .count();
        assert!(cargo_only > other_only);
    }
}
