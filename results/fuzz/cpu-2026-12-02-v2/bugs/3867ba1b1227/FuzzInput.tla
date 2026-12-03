------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<Set(Bool)>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<Seq(Bool)>>) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = <<<<{TRUE}>>, <<{FALSE}>>>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = (IF (FALSE => FALSE) => FALSE THEN var0 ELSE <<{ TRUE, FALSE }>>)
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \A q3 \in { [ indexedArg4 \in {"1"} |-> [field0 |-> <<TRUE>>] ],
    [ indexedArg5 \in {"2"} |-> [field0 |-> <<FALSE>>] ],
    [ indexedArg6 \in {"3"} |-> [field0 |-> <<TRUE>>] ] }:
    FALSE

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
