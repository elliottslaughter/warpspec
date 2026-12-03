------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: Bool });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in DOMAIN ([
        terminalArg1 \in { {[field0 |-> TRUE]}, {[field0 |-> FALSE]} } |->
          FALSE
      ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in {{
            filtered2 \in
              { [field0 |-> FALSE], [field0 |-> FALSE], [field0 |-> FALSE] }:
              FALSE
          }}
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  [
    (Head(<<<<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>>>>[step])) EXCEPT
      !["field0"] = FALSE
  ][
    "field0"
  ]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
