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
Init ==
  var0 = Tail([ terminalArg1 \in { TRUE, FALSE } |-> <<TRUE, FALSE>> ][FALSE])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = [
            terminalArg2 \in
              { [field0 |-> [field1 |-> TRUE]], [field0 |-> [field1 |-> FALSE]] } |->
              var0
          ][
            [field0 |-> [field1 |-> FALSE]]
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == { <<TRUE>>, <<FALSE>> } \notin { {<<TRUE>>}, {<<FALSE>>} } <=> FALSE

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
