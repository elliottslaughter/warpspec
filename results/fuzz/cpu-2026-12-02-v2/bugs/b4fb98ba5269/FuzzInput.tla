------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Bool);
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
Init == var0 = <<>> /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = [field0 |-> 1, field1 |-> <<<<TRUE>>, <<FALSE>>>>]["field1"][1]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q1 \in {<<FALSE>>[1]}: q1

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
  [](<>({ [ indexedArg2 \in {"1"} |-> [field2 |-> 1, field3 |-> <<TRUE>>] ],
    [ indexedArg3 \in {"2"} |-> [field2 |-> 2, field3 |-> <<FALSE>>] ],
    [ indexedArg4 \in {"3"} |-> [field2 |-> 3, field3 |-> <<TRUE>>] ] }
    \subseteq { [
        indexedArg5 \in {"1"} |->
          [field2 |-> 1, field3 |-> <<TRUE>>]
      ],
      [ indexedArg6 \in {"2"} |-> [field2 |-> 2, field3 |-> <<FALSE>>] ],
      [ indexedArg7 \in {"3"} |-> [field2 |-> 3, field3 |-> <<TRUE>>] ] }))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
