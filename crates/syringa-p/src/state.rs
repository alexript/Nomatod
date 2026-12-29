#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transition<S> {
    None,
    Push(S),
    Pop,
    Replace(S),
    Clear,
}

#[derive(Debug, Clone, Default)]
pub struct StateStack<S> {
    states: Vec<S>,
    pending: Vec<Transition<S>>,
}

impl<S> StateStack<S> {
    pub const fn new() -> Self {
        Self {
            states: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn with_state(state: S) -> Self {
        Self {
            states: vec![state],
            pending: Vec::new(),
        }
    }

    pub fn request(&mut self, transition: Transition<S>) {
        self.pending.push(transition);
    }

    pub fn apply_transitions(&mut self) {
        for transition in std::mem::take(&mut self.pending) {
            match transition {
                Transition::None => {}
                Transition::Push(state) => self.states.push(state),
                Transition::Pop => {
                    self.states.pop();
                }
                Transition::Replace(state) => {
                    self.states.pop();
                    self.states.push(state);
                }
                Transition::Clear => self.states.clear(),
            }
        }
    }

    pub fn update_top(&mut self, update: impl FnOnce(&mut S) -> Transition<S>) {
        if let Some(state) = self.states.last_mut() {
            let transition = update(state);
            self.request(transition);
        }
        self.apply_transitions();
    }

    pub fn top(&self) -> Option<&S> {
        self.states.last()
    }

    pub fn top_mut(&mut self) -> Option<&mut S> {
        self.states.last_mut()
    }

    pub fn iter(&self) -> impl Iterator<Item = &S> {
        self.states.iter()
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_transition_waits_for_the_tick_boundary() {
        let mut stack = StateStack::with_state("menu");
        stack.request(Transition::Push("playing"));
        assert_eq!(stack.top(), Some(&"menu"));
        assert_eq!(stack.len(), 1);
        stack.apply_transitions();
        assert_eq!(stack.top(), Some(&"playing"));
        assert_eq!(stack.len(), 2);
    }

    #[test]
    fn transitions_are_applied_in_request_order() {
        let mut stack = StateStack::with_state("boot");
        stack.request(Transition::Push("menu"));
        stack.request(Transition::Push("playing"));
        stack.request(Transition::Pop);
        stack.request(Transition::Replace("briefing"));
        stack.request(Transition::Push("playing"));
        stack.request(Transition::Clear);
        stack.request(Transition::Push("results"));
        stack.apply_transitions();
        assert_eq!(stack.iter().copied().collect::<Vec<_>>(), ["results"]);
    }

    #[test]
    fn update_top_applies_its_transition_before_returning() {
        let mut stack = StateStack::with_state("playing");
        stack.update_top(|_| Transition::Push("paused"));
        assert_eq!(stack.top(), Some(&"paused"));
        stack.update_top(|_| Transition::Pop);
        assert_eq!(stack.top(), Some(&"playing"));
        stack.update_top(|_| Transition::None);
        assert_eq!(stack.top(), Some(&"playing"));
    }

    #[test]
    fn empty_stack_rules_are_stable() {
        let mut stack = StateStack::new();
        stack.request(Transition::Pop);
        stack.request(Transition::Clear);
        stack.apply_transitions();
        assert!(stack.is_empty());
        stack.request(Transition::Replace("menu"));
        stack.apply_transitions();
        assert_eq!(stack.top(), Some(&"menu"));
        stack.update_top(|_| Transition::Clear);
        assert!(stack.is_empty());
        stack.update_top(|_| unreachable!());
        assert!(stack.is_empty());
    }
}
