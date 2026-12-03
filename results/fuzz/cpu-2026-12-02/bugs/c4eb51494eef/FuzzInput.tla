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
  @type: (((((Bool -> Bool)) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (IF FALSE
      THEN { [field0 |-> TRUE], [field0 |-> FALSE] }
      ELSE { [field0 |-> TRUE], [field0 |-> FALSE] })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { {
              filtered3 \in
                { [field0 |-> FALSE], [field0 |-> FALSE], [field0 |-> FALSE] }:
                FALSE
            },
            var0,
            { [field0 |-> TRUE], [field0 |-> FALSE] },
            var0 }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step >= step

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
Prop == [ [field0 |-> FALSE] EXCEPT !["field0"] = FALSE ]["field0"]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
