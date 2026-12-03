------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool) => Bool);
*)
Act3(actionArg2) == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*@type: (() => MODEL); *) LocalOp4 == "default_OF_MODEL" IN
      "default_OF_MODEL")
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { [
          indexedArg6 \in {<<[ indexedArg7 \in {TRUE} |-> TRUE ]>>} |->
            TRUE
        ],
        [
          indexedArg8 \in {<<[ indexedArg9 \in {FALSE} |-> FALSE ]>>} |->
            FALSE
        ] }:
        step < 5 /\ var0' = "default_OF_MODEL" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: (() => Bool); *) LocalOp1 == FALSE IN FALSE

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
Prop == IF \A q10 \in { <<TRUE>>, <<FALSE>> }: FALSE THEN FALSE ELSE FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
