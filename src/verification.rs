use serde::{Deserialize, Serialize};

use crate::{
    analysis::{ThermalInput, ThermalProfile},
    SCHEMA_VERSION,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RuleId(pub String);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Violation {
    pub rule: RuleId,
    pub severity: Severity,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalContext {
    pub input: ThermalInput,
    pub profile: ThermalProfile,
}

/// Read-only inputs available to verification rules. More contexts (ERC, DRC,
/// geometry) can be added without breaking existing rules.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VerificationContext {
    pub thermal: Option<ThermalContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub schema_version: String,
    pub source: String,
    pub violations: Vec<Violation>,
    pub passed: bool,
}

impl VerificationReport {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            source: source.into(),
            violations: Vec::new(),
            passed: true,
        }
    }

    pub fn add(&mut self, violation: Violation) {
        if violation.severity == Severity::Error {
            self.passed = false;
        }
        self.violations.push(violation);
    }
}

/// Port implemented by rule providers. Rules only inspect derived contexts and
/// never mutate the domain model.
pub trait VerificationRule {
    fn id(&self) -> RuleId;
    fn check(&self, context: &VerificationContext) -> Vec<Violation>;
}

pub fn verify(context: &VerificationContext, rules: &[&dyn VerificationRule]) -> VerificationReport {
    let source = context
        .thermal
        .as_ref()
        .map(|thermal| thermal.input.source.clone())
        .unwrap_or_default();
    let mut report = VerificationReport::new(source);
    for rule in rules {
        for violation in rule.check(context) {
            report.add(violation);
        }
    }
    report.violations.sort_by(|a, b| {
        a.rule
            .0
            .cmp(&b.rule.0)
            .then_with(|| a.subject.cmp(&b.subject))
    });
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    struct AlwaysFail;

    impl VerificationRule for AlwaysFail {
        fn id(&self) -> RuleId {
            RuleId("always-fail".into())
        }

        fn check(&self, _context: &VerificationContext) -> Vec<Violation> {
            vec![Violation {
                rule: self.id(),
                severity: Severity::Error,
                subject: "X1".into(),
                message: "failed".into(),
            }]
        }
    }

    #[test]
    fn report_fails_on_error_violation() {
        let report = verify(&VerificationContext::default(), &[&AlwaysFail]);
        assert!(!report.passed);
        assert_eq!(report.violations.len(), 1);
        assert_eq!(report.violations[0].rule, RuleId("always-fail".into()));
    }

    #[test]
    fn warnings_do_not_fail_report() {
        let mut report = VerificationReport::new("test");
        report.add(Violation {
            rule: RuleId("warn".into()),
            severity: Severity::Warning,
            subject: "R1".into(),
            message: "hot".into(),
        });
        assert!(report.passed);
    }
}
