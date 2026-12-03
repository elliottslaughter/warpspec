------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => { field0: Bool });
*)
Op1 == [field0 |-> FALSE]

(*
  @type: ((MODEL) => Bool);
*)
Act3(actionArg2) == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 \in { "", "", "" } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { (LET (*
          @type: (() => (Int -> Str));
        *)
        LocalOp5 == [ terminalArg6 \in { 1, 2, 3 } |-> "" ]
        IN
        [ terminalArg7 \in { 1, 2, 3 } |-> var0 ]),
        [ terminalArg8 \in { 1, 2, 3 } |-> "" ],
        [ terminalArg9 \in { 1, 2, 3 } |-> var0 ],
        [ terminalArg10 \in { 1, 2, 3 } |-> "" ],
        [ terminalArg11 \in { 1, 2, 3 } |-> var0 ],
        [ terminalArg12 \in { 1, 2, 3 } |-> "" ],
        [ terminalArg13 \in { 1, 2, 3 } |-> var0 ] }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
