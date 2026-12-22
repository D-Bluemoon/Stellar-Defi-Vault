// Quint model of the PoolMode state machine (issue #1103).
//
// The contract stores two independent flags: `paused` and `withdrawOnly`.
// `get_pool_mode()` derives the mode from them, and Paused wins over
// WithdrawOnly. `src/test_poolmode_conformance.rs` reads the TABLE lines
// below and checks each one against the real contract.
//
// Check with: quint run specs/poolmode.qnt --main poolmode --invariant safe

module poolmode {
  type State = { paused: bool, withdrawOnly: bool }

  type Action =
    | AdminPause
    | AdminUnpause
    | AdminEnterWithdrawOnly
    | AdminExitWithdrawOnly
    | GuardianPause

  pure val ALL_ACTIONS: Set[Action] =
    Set(AdminPause, AdminUnpause, AdminEnterWithdrawOnly, AdminExitWithdrawOnly, GuardianPause)

  pure val GUARDIAN_ACTIONS: Set[Action] = Set(GuardianPause)

  pure val ALL_STATES: Set[State] =
    Set(
      { paused: false, withdrawOnly: false },
      { paused: false, withdrawOnly: true },
      { paused: true, withdrawOnly: false },
      { paused: true, withdrawOnly: true }
    )

  // Transition function. Only the admin can clear `paused`; the guardian can
  // only set it.
  pure def apply(s: State, a: Action): State =
    if (a == AdminPause or a == GuardianPause) { ...s, paused: true }
    else if (a == AdminUnpause) { ...s, paused: false }
    else if (a == AdminEnterWithdrawOnly) { ...s, withdrawOnly: true }
    else { ...s, withdrawOnly: false }

  // Withdrawals and claims are open unless the pool is paused.
  pure def exitOpen(s: State): bool = not(s.paused)

  // Exit is open now, or one admin action away.
  pure def exitReachable(s: State): bool =
    exitOpen(s) or exitOpen(apply(s, AdminUnpause))

  // TABLE paused withdrawOnly action -> paused withdrawOnly
  // TABLE false false AdminPause -> true false
  // TABLE false false AdminUnpause -> false false
  // TABLE false false AdminEnterWithdrawOnly -> false true
  // TABLE false false AdminExitWithdrawOnly -> false false
  // TABLE false false GuardianPause -> true false
  // TABLE false true AdminPause -> true true
  // TABLE false true AdminUnpause -> false true
  // TABLE false true AdminEnterWithdrawOnly -> false true
  // TABLE false true AdminExitWithdrawOnly -> false false
  // TABLE false true GuardianPause -> true true
  // TABLE true false AdminPause -> true false
  // TABLE true false AdminUnpause -> false false
  // TABLE true false AdminEnterWithdrawOnly -> true true
  // TABLE true false AdminExitWithdrawOnly -> true false
  // TABLE true false GuardianPause -> true false
  // TABLE true true AdminPause -> true true
  // TABLE true true AdminUnpause -> false true
  // TABLE true true AdminEnterWithdrawOnly -> true true
  // TABLE true true AdminExitWithdrawOnly -> true false
  // TABLE true true GuardianPause -> true true

  var s: State
  var last: Action

  action init = all {
    s' = { paused: false, withdrawOnly: false },
    last' = AdminExitWithdrawOnly,
  }

  action step = {
    nondet a = ALL_ACTIONS.oneOf()
    all {
      s' = apply(s, a),
      last' = a,
    }
  }

  // Exit stays reachable from every state.
  val exitAlwaysReachable = ALL_STATES.forall(x => exitReachable(x))

  // The guardian cannot reach Normal: every guardian action leaves the pool paused.
  val guardianCannotUnpause =
    ALL_STATES.forall(x => GUARDIAN_ACTIONS.forall(a => apply(x, a).paused))

  // No dead states: every state has an action that changes it.
  val noDeadState =
    ALL_STATES.forall(x => ALL_ACTIONS.exists(a => apply(x, a) != x))

  // Reachable-state invariant: right after a guardian action the pool is paused.
  val guardianLeavesPaused = (last == GuardianPause) implies s.paused

  val safe = all {
    exitAlwaysReachable,
    guardianCannotUnpause,
    noDeadState,
    guardianLeavesPaused,
  }
}
