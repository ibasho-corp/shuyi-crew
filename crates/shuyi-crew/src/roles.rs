//! Which model and effort each role of a run takes.
//!
//! A work item names a model pair, one member from each family (a
//! ticket's `model: opus-5.5 / gpt-6.1-sol`), and an effort. [`ROLES`]
//! maps each role to a member of that pair and an effort; the validator
//! takes the member the worker doesn't, so its judgement comes from the
//! other family (Shuyi Engine's research report 2925, row 39). When only
//! one member is available, every role takes it, unless the user chose a
//! model for the validator.
//!
//! How deep a session's sub-agents nest is the harness's own limit, never
//! set here (the report's row 41).

/// A role in a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Plans the run's waves.
    Planner,
    /// Works an item in its own worktree.
    Worker,
    /// Checks a worker's result against the item's acceptance.
    Validator,
    /// Looks back over a finished run.
    Retro,
}

/// A member of an item's model pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    /// The pair's first model.
    First,
    /// The pair's second model, of the other family.
    Second,
}

impl Member {
    /// The other member of the pair.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// An effort, as a ticket's `effort:` line writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effort {
    /// `low`.
    Low,
    /// `medium`.
    Medium,
    /// `high`.
    High,
    /// `max`.
    Max,
}

impl Effort {
    /// The effort a ticket's `effort:` line names, if it names one.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "max" => Some(Self::Max),
            _ => None,
        }
    }

    /// The effort's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Max => "max",
        }
    }
}

/// Where a role's effort comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffortRule {
    /// The item's own effort.
    Item,
    /// This effort, whatever the item's.
    Fixed(Effort),
}

/// One row of the roles' table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleRow {
    /// The role.
    pub role: Role,
    /// The member of the pair it takes when both are available.
    pub member: Member,
    /// Its effort.
    pub effort: EffortRule,
}

/// The roles' table: the worker works at the item's effort on the pair's
/// first member; the planner and the retro take the same member; the
/// validator takes the other, at high effort.
pub const ROLES: [RoleRow; 4] = [
    RoleRow {
        role: Role::Planner,
        member: Member::First,
        effort: EffortRule::Fixed(Effort::High),
    },
    RoleRow {
        role: Role::Worker,
        member: Member::First,
        effort: EffortRule::Item,
    },
    RoleRow {
        role: Role::Validator,
        member: Member::Second,
        effort: EffortRule::Fixed(Effort::High),
    },
    RoleRow {
        role: Role::Retro,
        member: Member::First,
        effort: EffortRule::Fixed(Effort::Medium),
    },
];

/// An item's model pair, as its `model:` line writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPair {
    /// The first model.
    pub first: String,
    /// The second model, of the other family.
    pub second: String,
}

impl ModelPair {
    /// The pair `first / second`, or `None` without exactly two non-empty
    /// names.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('/').map(str::trim);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(first), Some(second), None) if !first.is_empty() && !second.is_empty() => {
                Some(Self {
                    first: first.to_owned(),
                    second: second.to_owned(),
                })
            }
            _ => None,
        }
    }

    /// The model of `member`.
    pub fn model(&self, member: Member) -> &str {
        match member {
            Member::First => &self.first,
            Member::Second => &self.second,
        }
    }
}

/// Which members of the pair the user can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Available {
    /// The first member's family can run.
    pub first: bool,
    /// The second member's family can run.
    pub second: bool,
}

impl Available {
    fn has(self, member: Member) -> bool {
        match member {
            Member::First => self.first,
            Member::Second => self.second,
        }
    }
}

/// A role's model and effort for one item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    /// The model.
    pub model: String,
    /// The effort.
    pub effort: Effort,
}

/// `role`'s model and effort for an item of `pair` and `effort`, with
/// `available` members and the user's choice of a validator model, if
/// any; `None` when no member is available.
///
/// A role whose member is unavailable takes the other. The validator,
/// when its member is unavailable, takes `validator_override` first.
pub fn assign(
    role: Role,
    pair: &ModelPair,
    effort: Effort,
    available: Available,
    validator_override: Option<&str>,
) -> Option<Assignment> {
    let row = ROLES.iter().find(|r| r.role == role)?;
    let effort = match row.effort {
        EffortRule::Item => effort,
        EffortRule::Fixed(e) => e,
    };
    let model = if available.has(row.member) {
        pair.model(row.member).to_owned()
    } else if let (Role::Validator, Some(chosen)) = (role, validator_override) {
        chosen.to_owned()
    } else if available.has(row.member.other()) {
        pair.model(row.member.other()).to_owned()
    } else {
        return None;
    };
    Some(Assignment { model, effort })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Available = Available {
        first: true,
        second: true,
    };

    fn pair() -> ModelPair {
        ModelPair::parse("opus-5.5 / gpt-6.1-sol").unwrap_or_else(|| panic!("pair"))
    }

    fn model(role: Role, available: Available, chosen: Option<&str>) -> Option<String> {
        assign(role, &pair(), Effort::Medium, available, chosen).map(|a| a.model)
    }

    #[test]
    fn every_role_has_one_row() {
        for role in [Role::Planner, Role::Worker, Role::Validator, Role::Retro] {
            assert_eq!(
                ROLES.iter().filter(|r| r.role == role).count(),
                1,
                "{role:?}"
            );
        }
    }

    #[test]
    fn with_both_the_validator_takes_the_other_family() {
        let worker = model(Role::Worker, BOTH, None);
        let validator = model(Role::Validator, BOTH, None);
        assert_eq!(worker.as_deref(), Some("opus-5.5"));
        assert_eq!(validator.as_deref(), Some("gpt-6.1-sol"));
    }

    #[test]
    fn with_one_every_role_takes_it() {
        let only_second = Available {
            first: false,
            second: true,
        };
        for role in [Role::Planner, Role::Worker, Role::Validator, Role::Retro] {
            assert_eq!(
                model(role, only_second, None).as_deref(),
                Some("gpt-6.1-sol")
            );
        }
        let only_first = Available {
            first: true,
            second: false,
        };
        assert_eq!(
            model(Role::Validator, only_first, None).as_deref(),
            Some("opus-5.5")
        );
    }

    #[test]
    fn the_users_choice_takes_the_missing_validator() {
        let only_first = Available {
            first: true,
            second: false,
        };
        assert_eq!(
            model(Role::Validator, only_first, Some("sonnet-5.5")).as_deref(),
            Some("sonnet-5.5")
        );
        // The choice is for a missing member only, and only the validator's.
        assert_eq!(
            model(Role::Validator, BOTH, Some("sonnet-5.5")).as_deref(),
            Some("gpt-6.1-sol")
        );
        assert_eq!(
            model(Role::Worker, only_first, Some("sonnet-5.5")).as_deref(),
            Some("opus-5.5")
        );
    }

    #[test]
    fn with_none_available_no_role_is_assigned() {
        let none = Available {
            first: false,
            second: false,
        };
        assert_eq!(model(Role::Worker, none, None), None);
    }

    #[test]
    fn the_worker_takes_the_items_effort_the_others_their_own() {
        let effort = |role| assign(role, &pair(), Effort::Low, BOTH, None).map(|a| a.effort);
        assert_eq!(effort(Role::Worker), Some(Effort::Low));
        assert_eq!(effort(Role::Validator), Some(Effort::High));
        assert_eq!(effort(Role::Planner), Some(Effort::High));
        assert_eq!(effort(Role::Retro), Some(Effort::Medium));
    }

    #[test]
    fn pairs_and_efforts_parse() {
        assert_eq!(ModelPair::parse("a/b").map(|p| p.second), Some("b".into()));
        assert_eq!(ModelPair::parse("a"), None);
        assert_eq!(ModelPair::parse("a / "), None);
        assert_eq!(ModelPair::parse("a / b / c"), None);
        assert_eq!(Effort::parse(" high "), Some(Effort::High));
        assert_eq!(Effort::parse("huge"), None);
        assert_eq!(Effort::Max.name(), "max");
    }
}
