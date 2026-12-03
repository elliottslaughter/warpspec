------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Bool -> Bool);
  *)
  var0

VARIABLE
  (*
    @type: Set(Bool);
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Set((Str -> Str)), ((MODEL -> Bool) -> Bool)) => Bool);
*)
Op4(parameter2, parameter3) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {[field0 |-> [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ],
        field1 |-> ""][
        "field0"
      ]}
    /\ var1 = { TRUE, FALSE }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = (CHOOSE bound6 \in { var0, var0 }:
            [field2 |-> <<<<TRUE>>, <<FALSE>>>>, field3 |-> "default_OF_MODEL"][
              "field2"
            ][
              1
            ][
              1
            ])
        /\ UNCHANGED var1
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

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
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
