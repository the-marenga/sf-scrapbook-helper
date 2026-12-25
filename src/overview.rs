use std::collections::HashSet;

use crate::AccountIdent;

#[derive(Default, Debug)]
pub struct OverviewState {
    pub selected: HashSet<AccountIdent>,
    pub action: Option<ActionSelection>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ActionSelection {
    Multi,
    Character(AccountIdent),
}

#[derive(Debug, Clone, Copy)]
pub enum OverviewAction {
    Logout,
    AutoBattle(bool),
}
