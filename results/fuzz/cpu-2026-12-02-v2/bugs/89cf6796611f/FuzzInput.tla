------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (MODEL -> Bool);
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
Act1 ==
  var0'
    = [ terminalArg2 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0 = [ terminalArg3 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |-> FALSE ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in {<<
            <<[ indexedArg4 \in {"value1_OF_MODEL"} |-> TRUE ]>>, <<
              [ indexedArg5 \in {"value2_OF_MODEL"} |-> FALSE ]
            >>
          >>[
            1
          ][
            1
          ]}
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == Head(<<<<TRUE, FALSE>>>>[1]) = FALSE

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
  { "model6_OF_MODEL", "model7_OF_MODEL", "default_OF_MODEL", "default_OF_MODEL"
  }
    \subseteq { "value1_OF_MODEL", "value2_OF_MODEL" }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
