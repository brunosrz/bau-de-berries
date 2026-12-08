use commerce::{OperationState, transition};

#[test]
fn only_pending_operations_can_be_completed() {
    assert_eq!(
        transition(OperationState::Pending, OperationState::Completed),
        Ok(OperationState::Completed)
    );
    assert!(transition(OperationState::Completed, OperationState::Completed).is_err());
}
