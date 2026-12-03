------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: Str });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Set(Int), Str) => Bool);
*)
Op3(parameter1, parameter2) == FALSE

(*
  @type: (() => Bool);
*)
Act4 ==
  var0'
    = (var0 \union { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] })
      \union var0

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { { [field0 |-> ""], [field0 |-> ""], [field0 |-> ""] },
        { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] },
        { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] },
        { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] },
        { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] },
        { [field0 |-> "1"], [field0 |-> "2"], [field0 |-> "3"] } }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in Head((SubSeq((SubSeq([
            terminalArg5 \in { TRUE, FALSE } |->
              [
                terminalArg6 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                  <<
                    {{[field0 |-> "1"]}}, {{[field0 |-> "2"]}}, {{[field0 |->
                        "3"]}}
                  >>
              ]
          ][
            FALSE
          ][
            "default_OF_MODEL"
          ], 1, 1)), 1, 1)
            \o <<
              {{[field0 |-> "1"]}}, {{[field0 |-> "2"]}}, {{[field0 |-> "3"]}}
            >>))
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step < (CASE ENABLED (<<TRUE, FALSE>>[step]) -> 1)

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
Prop == [ <<"default_OF_MODEL", FALSE>> EXCEPT ![2] = FALSE ][2]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
